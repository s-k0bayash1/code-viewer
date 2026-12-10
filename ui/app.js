'use strict';

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

// プレビューのURL。開発用スタブ（ブラウザでの画面確認）でのみ差し替える
const PREVIEW_BASE = window.__CV_PREVIEW_BASE__ || 'cvfile://localhost/';
const CHUNK = 500; // content-visibility をかける行のまとまり
const LH = 20; // 1行の高さ(px)。style.css の --lh と揃える
const PAD_TOP = 6; // .code の上余白
const MAX_PANES = 4;

const $ = (id) => document.getElementById(id);
const els = {
  tree: $('tree'),
  outline: $('outline'),
  panes: $('panes'),
  welcome: $('welcome'),
  crumbs: $('crumbs'),
  status: $('index-status'),
  toggle: $('view-toggle'),
  back: $('btn-back'),
  forward: $('btn-forward'),
};

const state = {
  ws: null, // { root, name }
  indexReady: false,
  mdMode: 'preview',
  expanded: new Map(), // ツリーで展開済みのフォルダ: rel -> 子要素のコンテナ
  panes: [],
  active: null, // 操作対象のペイン
  closed: [], // 閉じたタブ（⌘⇧Tで開き直す）
  outlineFor: undefined,
  revealed: undefined,
};

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const encodeRel = (rel) => rel.split('/').map(encodeURIComponent).join('/');
const baseName = (rel) => rel.slice(rel.lastIndexOf('/') + 1);
const dirName = (rel) => (rel.includes('/') ? rel.slice(0, rel.lastIndexOf('/')) : '');

let toastTimer = null;
function toast(msg) {
  let t = $('toast');
  if (!t) {
    t = document.createElement('div');
    t.id = 'toast';
    Object.assign(t.style, {
      position: 'fixed', bottom: '18px', left: '50%', transform: 'translateX(-50%)',
      background: 'var(--fg)', color: 'var(--bg)', padding: '7px 14px', borderRadius: '8px',
      zIndex: 30, fontSize: '13px', pointerEvents: 'none',
    });
    document.body.appendChild(t);
  }
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), 2200);
}

/* ---------- ペインとタブ ---------- */

let tabSeq = 0;

function newTab(rel, view, mode) {
  const kind = view.preview;
  let m = mode || (kind === 'image' ? 'preview' : kind === 'markdown' ? state.mdMode : 'code');
  if (view.binary && kind !== 'image') m = 'code';
  if (m === 'preview' && !kind) m = 'code';
  return { id: ++tabSeq, rel, view, mode: m, scrollTop: 0, scrollLeft: 0, lineText: null, transient: true };
}

class Pane {
  constructor() {
    const el = document.createElement('div');
    el.className = 'pane';
    el.innerHTML =
      '<div class="tabbar"><div class="tabs"></div>' +
      '<button class="icon split" title="右に分割 (⌘\\)">&#x25EB;</button></div>' +
      '<div class="body"><div class="code" tabindex="-1" hidden></div>' +
      '<iframe class="preview" hidden></iframe><div class="image-view" hidden></div>' +
      '<div class="message"></div></div>';
    this.el = el;
    this.tabsEl = el.querySelector('.tabs');
    this.body = el.querySelector('.body');
    this.code = el.querySelector('.code');
    this.preview = el.querySelector('.preview');
    this.image = el.querySelector('.image-view');
    this.message = el.querySelector('.message');
    this.tabs = [];
    this.tab = null; // 表示中のタブ
    this.rendered = null; // .code に描画済みのタブID
    this.back = [];
    this.fwd = [];

    el.querySelector('.split').addEventListener('click', () => splitRight(this));
    el.addEventListener('mousedown', () => setActivePane(this), true);
    this.code.addEventListener('click', (e) => onCodeClick(this, e));
    this.code.addEventListener('mousedown', (e) => {
      if (e.metaKey) e.preventDefault(); // ⌘クリックで選択が始まらないようにする
    });
    this.tabsEl.addEventListener('mousedown', (e) => onTabMouseDown(this, e));
    this.tabsEl.addEventListener('dblclick', (e) => {
      const t = this.tabFromEvent(e);
      if (t) {
        t.transient = false;
        this.renderTabs();
      }
    });
    this.showMessage('ファイルを選択してください（⌘P で検索）');
  }

  tabFromEvent(e) {
    const el = e.target.closest('.tab');
    return el && this.tabs.find((t) => t.id === Number(el.dataset.id));
  }

  showPane(which) {
    this.code.hidden = which !== 'code';
    this.preview.hidden = which !== 'preview';
    this.image.hidden = which !== 'image';
    this.message.hidden = which !== 'message';
  }

  showMessage(text) {
    this.message.textContent = text;
    this.showPane('message');
  }

  /** 表示中のタブのスクロール位置を覚えておく */
  saveScroll() {
    const t = this.tab;
    if (t && t.mode === 'code' && this.rendered === t.id && !this.code.hidden) {
      t.scrollTop = this.code.scrollTop;
      t.scrollLeft = this.code.scrollLeft;
    }
  }

  loc() {
    if (!this.tab) return null;
    this.saveScroll();
    const t = this.tab;
    return { rel: t.rel, scrollTop: t.scrollTop, scrollLeft: t.scrollLeft, mode: t.mode };
  }

  activate(tab) {
    if (this.tab && this.tab !== tab) this.saveScroll();
    this.tab = tab;
    if (this.rendered !== tab.id) {
      renderCode(this, tab.view);
      this.rendered = tab.id;
      this.applyMode();
      this.code.scrollTop = tab.scrollTop;
      this.code.scrollLeft = tab.scrollLeft;
    }
    this.renderTabs();
    if (this === state.active) updateChrome();
  }

  setMode(mode) {
    const tab = this.tab;
    if (!tab || (mode === 'preview' && !tab.view.preview)) return;
    this.saveScroll();
    tab.mode = mode;
    if (tab.view.preview === 'markdown') state.mdMode = mode;
    this.applyMode();
    if (mode === 'code') {
      this.code.scrollTop = tab.scrollTop;
      this.code.scrollLeft = tab.scrollLeft;
    }
    if (this === state.active) updateChrome();
  }

  applyMode() {
    const tab = this.tab;
    const kind = tab.view.preview;
    if (finder.pane === this) closeFind();
    if (tab.mode === 'code') {
      this.showPane('code');
      return;
    }
    const src = `${PREVIEW_BASE}${encodeRel(tab.rel)}?t=${Date.now()}`;
    if (kind === 'image') {
      this.image.innerHTML = `<img src="${esc(src)}" alt="">`;
      this.showPane('image');
      return;
    }
    // どちらもアプリ本体とは別オリジンに隔離する。Markdownで動くのは、CSPで許可した同梱のmermaidだけ。
    // allow-same-origin は付けない（付けるとプレビュー中のページがフォルダ内の任意のファイルを読めてしまう）
    this.preview.setAttribute('sandbox', kind === 'html' ? 'allow-scripts allow-forms allow-modals' : 'allow-scripts');
    this.preview.src = src;
    this.showPane('preview');
  }

  renderTabs() {
    const count = {};
    for (const t of this.tabs) count[baseName(t.rel)] = (count[baseName(t.rel)] || 0) + 1;
    this.tabsEl.innerHTML = this.tabs
      .map((t) => {
        const name = baseName(t.rel);
        // 同じ名前のファイルが並ぶときは親フォルダ名を添える
        const dir = count[name] > 1 ? `<span class="dir">${esc(baseName(dirName(t.rel)) || '/')}</span>` : '';
        const cls = `tab${t === this.tab ? ' on' : ''}${t.transient ? ' transient' : ''}`;
        return `<div class="${cls}" data-id="${t.id}" title="${esc(t.rel)}"><span class="nm">${esc(name)}</span>${dir}<span class="x" title="閉じる (⌘W)">&#xD7;</span></div>`;
      })
      .join('');
    const on = this.tabsEl.querySelector('.tab.on');
    if (on) on.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  clear() {
    this.tab = null;
    this.rendered = null;
    this.code.innerHTML = '';
    this.preview.removeAttribute('src');
    this.image.innerHTML = '';
    this.renderTabs();
    this.showMessage('ファイルを選択してください（⌘P で検索）');
  }
}

function makeSplitter() {
  const sp = document.createElement('div');
  sp.className = 'psplit';
  sp.addEventListener('mousedown', (e) => {
    e.preventDefault();
    const a = sp.previousElementSibling;
    const b = sp.nextElementSibling;
    // 現在の幅をそのまま比率にしてから、隣り合う2つだけを動かす
    for (const p of state.panes) p.el.style.flex = `${p.el.offsetWidth} 1 0`;
    const wa = a.offsetWidth;
    const wb = b.offsetWidth;
    const startX = e.clientX;
    sp.classList.add('drag');
    const move = (ev) => {
      const dx = Math.max(-wa + 180, Math.min(wb - 180, ev.clientX - startX));
      a.style.flex = `${wa + dx} 1 0`;
      b.style.flex = `${wb - dx} 1 0`;
    };
    const up = () => {
      sp.classList.remove('drag');
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  });
  return sp;
}

/** after の右に新しいペインを作る（after が null なら末尾） */
function addPane(after) {
  const p = new Pane();
  if (!after || !state.panes.length) {
    if (state.panes.length) els.panes.appendChild(makeSplitter());
    els.panes.appendChild(p.el);
    state.panes.push(p);
  } else {
    after.el.after(makeSplitter(), p.el);
    state.panes.splice(state.panes.indexOf(after) + 1, 0, p);
  }
  for (const x of state.panes) x.el.style.flex = '1 1 0';
  return p;
}

function removePane(pane) {
  const i = state.panes.indexOf(pane);
  if (i < 0 || state.panes.length === 1) return;
  if (finder.pane === pane) closeFind();
  const prev = pane.el.previousElementSibling;
  const next = pane.el.nextElementSibling;
  if (prev && prev.classList.contains('psplit')) prev.remove();
  else if (next && next.classList.contains('psplit')) next.remove();
  pane.el.remove();
  state.panes.splice(i, 1);
  if (state.active === pane) {
    state.active = null;
    setActivePane(state.panes[Math.max(0, i - 1)]);
  }
}

function setActivePane(pane) {
  if (!pane || state.active === pane) return;
  state.active = pane;
  for (const p of state.panes) p.el.classList.toggle('active', p === pane);
  if (finder.pane && finder.pane !== pane) closeFind();
  updateChrome();
}

/** ツールバー・アウトライン・ツリーの選択を、操作対象のペインに合わせる */
function updateChrome() {
  const pane = state.active;
  const tab = pane && pane.tab;
  els.back.disabled = !pane || !pane.back.length;
  els.forward.disabled = !pane || !pane.fwd.length;
  if (!tab) {
    els.crumbs.innerHTML = state.ws ? `<b>${esc(state.ws.name)}</b>` : '';
    els.toggle.hidden = true;
    loadOutline(null);
    return;
  }
  const parts = tab.rel.split('/');
  const last = parts.pop();
  els.crumbs.innerHTML = esc([state.ws.name, ...parts].join(' / ')) + ' / <b>' + esc(last) + '</b>';
  els.crumbs.title = tab.rel;
  const kind = tab.view.preview;
  els.toggle.hidden = !kind || kind === 'image' || tab.view.binary;
  els.toggle.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.mode === tab.mode));
  if (state.outlineFor !== tab.rel) loadOutline(tab.rel);
  if (state.revealed !== tab.rel) {
    state.revealed = tab.rel;
    revealInTree(tab.rel);
  }
}

/**
 * ペインでファイルを開く。
 * opts.line / opts.col / opts.len: 位置と強調する範囲
 * opts.pin: 一時タブにしない
 * opts.push=false: 履歴に積まない
 */
async function openIn(pane, rel, opts = {}) {
  const { push = true } = opts;
  setActivePane(pane);
  const cur = pane.tab;
  if (push && cur && !(cur.rel === rel && opts.line == null)) {
    pane.back.push(pane.loc());
    pane.fwd = [];
  }
  await showIn(pane, rel, opts);
  if (pane === state.active) updateChrome();
}

async function showIn(pane, rel, opts = {}) {
  let tab = pane.tabs.find((t) => t.rel === rel);
  if (!tab || opts.reload) {
    let view;
    try {
      view = await invoke('read_file', { rel });
    } catch (e) {
      toast(String(e));
      return;
    }
    tab = pane.tabs.find((t) => t.rel === rel); // 読み込み中に同じファイルが開かれていないか
    if (tab) {
      tab.view = view;
      tab.lineText = null;
      if (pane.rendered === tab.id) pane.rendered = null;
    } else {
      tab = newTab(rel, view, opts.mode);
      placeTab(pane, tab);
    }
  }
  if (opts.pin) tab.transient = false;
  pane.activate(tab);
  if (opts.mode && tab.mode !== opts.mode) pane.setMode(opts.mode);

  if (opts.line != null) {
    if (tab.mode !== 'code') pane.setMode('code');
    scrollToLine(pane, opts.line, opts.col, opts.len);
  } else if (opts.scrollTop != null && tab.mode === 'code') {
    pane.code.scrollTop = opts.scrollTop;
    pane.code.scrollLeft = opts.scrollLeft || 0;
    pane.saveScroll();
  }
}

/** 一時タブがあればそれと入れ替え、なければ表示中のタブの右に置く */
function placeTab(pane, tab) {
  const i = pane.tabs.indexOf(pane.tab);
  if (pane.tab && pane.tab.transient) {
    pane.tabs[i] = tab;
  } else {
    pane.tabs.splice(i + 1, 0, tab);
  }
}

function closeTab(pane, tab, remember = true) {
  const i = pane.tabs.indexOf(tab);
  if (i < 0) return;
  if (pane.tab === tab) pane.saveScroll();
  pane.tabs.splice(i, 1);
  if (remember) {
    state.closed.push({ rel: tab.rel, scrollTop: tab.scrollTop, scrollLeft: tab.scrollLeft, mode: tab.mode });
    if (state.closed.length > 30) state.closed.shift();
  }
  if (pane.tab !== tab) {
    pane.renderTabs();
    return;
  }
  pane.tab = null;
  const next = pane.tabs[i] || pane.tabs[i - 1];
  if (next) pane.activate(next);
  else if (state.panes.length > 1) removePane(pane);
  else pane.clear();
  if (pane === state.active) updateChrome();
}

/** 表示中のタブを右のペインにも開く */
function splitRight(pane = state.active) {
  if (!pane) return;
  if (state.panes.length >= MAX_PANES) {
    toast(`分割は${MAX_PANES}つまでです`);
    return;
  }
  const src = pane.tab;
  const p = addPane(pane);
  setActivePane(p);
  if (src) {
    pane.saveScroll();
    const t = { ...newTab(src.rel, src.view, src.mode), transient: false, scrollTop: src.scrollTop, scrollLeft: src.scrollLeft };
    p.tabs.push(t);
    p.activate(t);
  }
}

/** 右隣のペイン（なければ作る）で開く */
function openToSide(rel, opts = {}) {
  const i = state.panes.indexOf(state.active);
  let target = state.panes[i + 1];
  if (!target) target = state.panes.length < MAX_PANES ? addPane(state.active) : state.panes[i - 1] || state.active;
  return openIn(target, rel, opts);
}

function cycleTab(d) {
  const pane = state.active;
  if (!pane || pane.tabs.length < 2) return;
  const i = pane.tabs.indexOf(pane.tab);
  pane.activate(pane.tabs[(i + d + pane.tabs.length) % pane.tabs.length]);
}

function reopenClosed() {
  const c = state.closed.pop();
  if (c && state.active) openIn(state.active, c.rel, { pin: true, mode: c.mode, scrollTop: c.scrollTop, scrollLeft: c.scrollLeft });
}

/** 別のペインへタブを移す（index は移動先での位置） */
function moveTab(src, tab, dst, index) {
  if (src === dst) {
    const from = src.tabs.indexOf(tab);
    src.tabs.splice(from, 1);
    src.tabs.splice(index > from ? index - 1 : index, 0, tab);
    src.renderTabs();
    return;
  }
  if (src.tab === tab) src.saveScroll();
  const existing = dst.tabs.find((t) => t.rel === tab.rel);
  const moved = existing || { ...tab, id: ++tabSeq, transient: false, lineText: null };
  if (!existing) dst.tabs.splice(Math.min(index, dst.tabs.length), 0, moved);
  closeTab(src, tab, false);
  setActivePane(dst);
  dst.activate(moved);
}

/* ---------- タブのドラッグ ---------- */

function onTabMouseDown(pane, e) {
  const tab = pane.tabFromEvent(e);
  if (!tab) return;
  if (e.button === 1 || (e.button === 0 && e.target.closest('.x'))) {
    e.preventDefault();
    e.stopPropagation();
    closeTab(pane, tab);
    return;
  }
  if (e.button !== 0) return;
  setActivePane(pane);
  if (pane.tab !== tab) pane.activate(tab);
  startTabDrag(pane, tab, e);
}

function startTabDrag(pane, tab, e) {
  const startX = e.clientX;
  const startY = e.clientY;
  let ghost = null;
  let drop = null;

  const clearDropMarks = () => {
    document.querySelectorAll('.drop-before,.drop-after,.drop-end,.drop-target,.drop-split').forEach((el) =>
      el.classList.remove('drop-before', 'drop-after', 'drop-end', 'drop-target', 'drop-split'));
  };

  const move = (ev) => {
    if (!ghost) {
      if (Math.abs(ev.clientX - startX) + Math.abs(ev.clientY - startY) < 6) return;
      ghost = document.createElement('div');
      ghost.className = 'tab-ghost';
      ghost.textContent = baseName(tab.rel);
      document.body.appendChild(ghost);
    }
    ghost.style.left = `${ev.clientX + 10}px`;
    ghost.style.top = `${ev.clientY + 8}px`;
    clearDropMarks();
    drop = null;
    const under = document.elementFromPoint(ev.clientX, ev.clientY);
    const paneEl = under && under.closest('.pane');
    const target = paneEl && state.panes.find((p) => p.el === paneEl);
    if (!target) return;
    if (under.closest('.tabbar')) {
      // タブの中央より左なら前に、右なら後ろに入れる
      const tabEls = [...target.tabsEl.children];
      let index = tabEls.length;
      for (let i = 0; i < tabEls.length; i++) {
        const r = tabEls[i].getBoundingClientRect();
        if (ev.clientX < r.left + r.width / 2) {
          index = i;
          break;
        }
      }
      if (index < tabEls.length) tabEls[index].classList.add('drop-before');
      else if (tabEls.length) tabEls[tabEls.length - 1].classList.add('drop-after');
      else target.tabsEl.classList.add('drop-end');
      drop = { kind: 'tab', pane: target, index };
    } else if (under.closest('.body')) {
      // 本文の右側に落とすと右に分割、それ以外はそのペインに移す
      const r = target.body.getBoundingClientRect();
      const lastTabOfSelf = target === pane && pane.tabs.length === 1;
      if (ev.clientX > r.left + r.width * 0.7 && state.panes.length < MAX_PANES && !lastTabOfSelf) {
        target.body.classList.add('drop-split');
        drop = { kind: 'split', pane: target };
      } else if (target !== pane) {
        target.body.classList.add('drop-target');
        drop = { kind: 'tab', pane: target, index: target.tabs.length };
      }
    }
  };

  const up = () => {
    window.removeEventListener('mousemove', move);
    window.removeEventListener('mouseup', up);
    clearDropMarks();
    if (ghost) ghost.remove();
    if (!drop) return;
    if (drop.kind === 'split') moveTab(pane, tab, addPane(drop.pane), 0);
    else moveTab(pane, tab, drop.pane, drop.index);
  };

  window.addEventListener('mousemove', move);
  window.addEventListener('mouseup', up);
}

/* ---------- フォルダを開く ---------- */

async function pickFolder() {
  const path = await invoke('pick_folder');
  if (path) await openPath(path);
}

async function openPath(path, line) {
  let res;
  try {
    res = await invoke('open_path', { path });
  } catch (e) {
    toast(String(e));
    return;
  }
  state.ws = res;
  state.indexReady = false;
  state.expanded.clear();
  state.closed = [];
  state.outlineFor = undefined;
  state.revealed = undefined;
  closeFind();
  document.title = `${res.name} — Code Viewer`;
  els.status.textContent = '索引を作成中…';
  els.tree.innerHTML = '';
  els.outline.innerHTML = '';
  els.welcome.hidden = true;
  els.panes.hidden = false;
  document.body.appendChild(finder.bar);
  els.panes.innerHTML = '';
  state.panes = [];
  state.active = null;
  setActivePane(addPane(null));
  await renderDir(els.tree, '', 0);
  if (res.file) await openIn(state.active, res.file, { push: false, pin: true, line: line ?? undefined });
}

listen('index-status', (e) => {
  const s = e.payload;
  if (!state.ws || s.root !== state.ws.root) return;
  state.indexReady = true;
  const sec = (s.millis / 1000).toFixed(1);
  els.status.textContent = `定義 ${s.defs.toLocaleString()} 件 · ${s.files.toLocaleString()} ファイル · ${sec}秒`;
});

listen('tauri://drag-drop', (e) => {
  const p = e.payload && e.payload.paths && e.payload.paths[0];
  if (p) openPath(p);
});

/* ---------- ファイルツリー ---------- */

async function renderDir(container, rel, depth) {
  let entries;
  try {
    entries = await invoke('list_dir', { rel });
  } catch (e) {
    container.innerHTML = `<div class="node" style="padding-left:${depth * 12 + 8}px">${esc(e)}</div>`;
    return;
  }
  const frag = document.createDocumentFragment();
  for (const ent of entries) {
    const node = document.createElement('div');
    node.className = 'node' + (ent.dir ? ' dir' : '');
    node.style.paddingLeft = `${depth * 12 + 4}px`;
    node.dataset.rel = ent.rel;
    node.innerHTML = `<span class="tw">${ent.dir ? '▸' : ''}</span><span class="nm">${esc(ent.name)}</span>`;
    frag.appendChild(node);
    if (ent.dir) {
      const kids = document.createElement('div');
      kids.hidden = true;
      kids.dataset.depth = depth + 1;
      frag.appendChild(kids);
      node.addEventListener('click', () => toggleDir(node, kids));
    } else {
      // クリックは一時タブ、ダブルクリックで固定、⌥クリックで右側に開く
      node.addEventListener('click', (e) => {
        if (e.altKey) openToSide(ent.rel, { pin: true });
        else openIn(state.active, ent.rel);
      });
      node.addEventListener('dblclick', () => openIn(state.active, ent.rel, { pin: true }));
    }
  }
  container.innerHTML = '';
  container.appendChild(frag);
}

async function toggleDir(node, kids, forceOpen = false) {
  const rel = node.dataset.rel;
  const open = forceOpen || kids.hidden;
  if (open && !state.expanded.has(rel)) {
    state.expanded.set(rel, kids);
    await renderDir(kids, rel, Number(kids.dataset.depth));
  }
  kids.hidden = !open;
  node.querySelector('.tw').textContent = open ? '▾' : '▸';
}

async function revealInTree(rel) {
  const parts = rel.split('/');
  let prefix = '';
  for (let i = 0; i < parts.length - 1; i++) {
    prefix = prefix ? `${prefix}/${parts[i]}` : parts[i];
    const node = els.tree.querySelector(`.node[data-rel="${CSS.escape(prefix)}"]`);
    if (!node) return;
    await toggleDir(node, node.nextElementSibling, true);
  }
  els.tree.querySelectorAll('.node.sel').forEach((n) => n.classList.remove('sel'));
  const node = els.tree.querySelector(`.node[data-rel="${CSS.escape(rel)}"]`);
  if (node) {
    node.classList.add('sel');
    node.scrollIntoView({ block: 'nearest' });
  }
}

/* ---------- コード表示 ---------- */

function renderCode(pane, view) {
  clearMarks(pane);
  if (view.binary) {
    pane.code.innerHTML = `<div style="padding:40px;color:var(--muted)">バイナリファイルのため表示できません（${view.size.toLocaleString()} バイト）</div>`;
    return;
  }
  const lines = view.lines;
  pane.code.style.setProperty('--gutter', `${String(lines.length).length}ch`);
  const parts = [];
  for (let start = 0; start < lines.length; start += CHUNK) {
    const n = Math.min(CHUNK, lines.length - start);
    parts.push(`<div class="chunk" style="--rows:${n}">`);
    for (let i = start; i < start + n; i++) parts.push(`<div class="L" data-n="${i + 1}">${lines[i]}</div>`);
    parts.push('</div>');
  }
  if (view.truncated) {
    parts.push('<div style="padding:12px 24px;color:var(--muted)">ファイルが大きいため先頭のみ表示しています</div>');
  }
  pane.code.innerHTML = parts.join('');
}

function back() {
  const pane = state.active;
  if (!pane || !pane.back.length) return;
  const here = pane.loc();
  if (here) pane.fwd.push(here);
  const to = pane.back.pop();
  showIn(pane, to.rel, { scrollTop: to.scrollTop, scrollLeft: to.scrollLeft, mode: to.mode }).then(updateChrome);
}

function forward() {
  const pane = state.active;
  if (!pane || !pane.fwd.length) return;
  const here = pane.loc();
  if (here) pane.back.push(here);
  const to = pane.fwd.pop();
  showIn(pane, to.rel, { scrollTop: to.scrollTop, scrollLeft: to.scrollLeft, mode: to.mode }).then(updateChrome);
}

/* ---------- 行・文字位置 ---------- */

function lineEl(pane, n) {
  const chunk = pane.code.children[Math.floor(n / CHUNK)];
  return chunk && chunk.children[n % CHUNK];
}

function lineIndexOf(el) {
  const chunk = el.parentElement;
  const ci = Array.prototype.indexOf.call(chunk.parentElement.children, chunk);
  return ci * CHUNK + Array.prototype.indexOf.call(chunk.children, el);
}

function paneOfNode(node) {
  const code = (node.nodeType === 3 ? node.parentElement : node).closest('.code');
  return code && state.panes.find((p) => p.code === code);
}

/** 行要素内のUTF-16オフセットを (テキストノード, オフセット) に変換する */
function domPos(line, offset) {
  const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  let node;
  let last = null;
  while ((node = walker.nextNode())) {
    const len = node.data.length;
    if (offset <= len) return [node, offset];
    offset -= len;
    last = node;
  }
  return last ? [last, last.data.length] : [line, 0];
}

function rangeIn(line, start, end) {
  const r = document.createRange();
  const [sn, so] = domPos(line, start);
  const [en, eo] = domPos(line, end);
  r.setStart(sn, so);
  r.setEnd(en, eo);
  return r;
}

function clearMarks(pane) {
  pane.code.querySelectorAll('.L.hit').forEach((e) => e.classList.remove('hit'));
  if (window.CSS && CSS.highlights) {
    CSS.highlights.delete('target');
    if (finder.pane === pane) {
      CSS.highlights.delete('find');
      CSS.highlights.delete('find-current');
    }
  }
}

function scrollToLine(pane, n, col, len) {
  const el = lineEl(pane, n);
  if (!el) return;
  clearMarks(pane);
  const top = PAD_TOP + n * LH;
  const view = pane.code.clientHeight;
  if (top < pane.code.scrollTop || top > pane.code.scrollTop + view - LH * 2) {
    pane.code.scrollTop = Math.max(0, top - view / 3);
  }
  el.classList.add('hit');
  if (col != null && len && CSS.highlights) {
    const r = rangeIn(el, col, col + len);
    CSS.highlights.set('target', new Highlight(r));
    ensureVisibleX(pane, r);
  } else {
    pane.code.scrollLeft = 0;
  }
  pane.saveScroll();
}

function ensureVisibleX(pane, range) {
  requestAnimationFrame(() => {
    const code = pane.code;
    const rr = range.getBoundingClientRect();
    const cr = code.getBoundingClientRect();
    const gutter = 80;
    if (rr.right > cr.right - 20) code.scrollLeft += rr.right - cr.right + cr.width / 3;
    else if (rr.left < cr.left + gutter) code.scrollLeft = Math.max(0, code.scrollLeft - (cr.left + gutter - rr.left) - 40);
    pane.saveScroll();
  });
}

/* ---------- 定義ジャンプ ---------- */

const WORD = /[\p{L}\p{N}_$]/u;

function wordAt(text, offset) {
  let s = offset;
  let e = offset;
  while (s > 0 && WORD.test(text[s - 1])) s--;
  while (e < text.length && WORD.test(text[e])) e++;
  if (s === e || /^\p{N}/u.test(text[s])) return null;
  return { word: text.slice(s, e), start: s };
}

function offsetInLine(line, node, offset) {
  const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  let total = 0;
  let n;
  while ((n = walker.nextNode())) {
    if (n === node) return total + offset;
    total += n.data.length;
  }
  return total;
}

function wordFromPoint(x, y) {
  const r = document.caretRangeFromPoint(x, y);
  if (!r) return null;
  const node = r.startContainer;
  const line = (node.nodeType === 3 ? node.parentElement : node).closest('.L');
  if (!line) return null;
  const w = wordAt(line.textContent, offsetInLine(line, node, r.startOffset));
  return w && { ...w, line: lineIndexOf(line), pane: paneOfNode(line) };
}

function wordFromSelection() {
  const sel = window.getSelection();
  if (!sel.rangeCount) return null;
  const node = sel.anchorNode;
  const pane = node && paneOfNode(node);
  if (!pane) return null;
  const line = (node.nodeType === 3 ? node.parentElement : node).closest('.L');
  if (!line) return null;
  const raw = sel.toString();
  const text = raw.trim();
  if (text && !/\s/.test(text)) {
    const r = sel.getRangeAt(0);
    const startLine = (r.startContainer.nodeType === 3 ? r.startContainer.parentElement : r.startContainer).closest('.L');
    // 選択範囲の先頭が同じ行にあるときだけ列が分かる
    const start =
      startLine === line ? offsetInLine(line, r.startContainer, r.startOffset) + (raw.length - raw.trimStart().length) : undefined;
    return { word: text, start, line: lineIndexOf(line), pane };
  }
  const w = wordAt(line.textContent, offsetInLine(line, node, sel.anchorOffset));
  return w && { ...w, line: lineIndexOf(line), pane };
}

async function gotoDefinition(target, toSide = false) {
  if (!target || !target.pane || !target.pane.tab) return;
  const { word, line, start, pane } = target;
  const from = pane.tab.rel;
  // 位置が分かれば、ファイル内のローカル変数やimportを手がかりに絞り込む（判断はバックエンド）
  const col = Number.isInteger(start) ? start : null;
  const res = await invoke('find_definition', { name: word, from, line: col === null ? null : line, col });
  if (!res.ready) {
    toast('索引を作成中です。少し待ってから再度お試しください');
    return;
  }
  const items = res.items;
  if (!items.length) {
    toast(res.at_definition ? `ここが「${word}」の定義です` : `「${word}」の定義が見つかりません`);
    return;
  }
  const jump = (d, side) => {
    const opts = { line: d.line, col: d.col, len: d.name.length };
    return side || toSide ? openToSide(d.path, opts) : openIn(pane, d.path, opts);
  };
  if (res.jump) return jump(items[0]);
  openPalette({
    placeholder: `「${word}」の定義 ${items.length} 件（⌘Enterで右側に開く）`,
    items,
    render: renderDef,
    accept: jump,
  });
}

function onCodeClick(pane, e) {
  if (!e.metaKey) return;
  e.preventDefault();
  window.getSelection().removeAllRanges();
  gotoDefinition(wordFromPoint(e.clientX, e.clientY), e.altKey);
}

/* ---------- アウトライン ---------- */

async function loadOutline(rel) {
  state.outlineFor = rel;
  els.outline.innerHTML = '';
  if (!rel) return;
  let defs = [];
  try {
    defs = await invoke('file_outline', { rel });
  } catch (_) {
    /* 対応していない言語 */
  }
  if (state.outlineFor !== rel) return;
  if (!defs.length) {
    els.outline.innerHTML = '<div class="sym" style="color:var(--muted)">（なし）</div>';
    return;
  }
  const frag = document.createDocumentFragment();
  for (const d of defs) {
    const row = document.createElement('div');
    row.className = 'sym';
    row.title = d.text;
    row.innerHTML = `<span class="kind">${esc(d.kind)}</span><span>${esc(d.name)}</span>`;
    row.addEventListener('click', () => openIn(state.active, rel, { line: d.line, col: d.col, len: d.name.length }));
    frag.appendChild(row);
  }
  els.outline.appendChild(frag);
}

/* ---------- パレット ---------- */

const palette = {
  el: $('palette'),
  input: $('palette-input'),
  list: $('palette-list'),
  opts: null,
  items: [],
  sel: 0,
  seq: 0,
};

function renderDef(d) {
  return `<div class="t"><span class="kind">${esc(d.kind)}</span><span class="name">${esc(d.name)}</span>` +
    `<span class="sub">${esc(d.path)}:${d.line + 1}</span></div><div class="sub mono">${esc(d.text)}</div>`;
}

function renderPath(rel) {
  return `<div class="t"><span class="name">${esc(baseName(rel))}</span><span class="sub">${esc(dirName(rel))}</span></div>`;
}

/**
 * opts: { placeholder, items?, query?(q) => Promise<items>, render(item), accept(item, toSide), value? }
 */
function openPalette(opts) {
  palette.opts = opts;
  palette.el.hidden = false;
  palette.input.placeholder = opts.placeholder || '';
  palette.input.value = opts.value || '';
  palette.input.focus();
  palette.input.select();
  refreshPalette();
}

function closePalette() {
  palette.el.hidden = true;
  palette.opts = null;
  palette.seq++;
}

async function refreshPalette() {
  const opts = palette.opts;
  if (!opts) return;
  const seq = ++palette.seq;
  const q = palette.input.value;
  let items = opts.items;
  if (opts.query) items = await opts.query(q);
  else if (q) items = items.filter((it) => JSON.stringify(it).toLowerCase().includes(q.toLowerCase()));
  if (seq !== palette.seq) return;
  palette.items = items || [];
  palette.sel = 0;
  drawPalette();
}

function drawPalette() {
  const { list } = palette;
  if (!palette.items.length) {
    list.innerHTML = `<div class="empty">${esc(palette.opts.emptyText || '一致するものがありません')}</div>`;
    return;
  }
  list.innerHTML = palette.items
    .map((it, i) => `<div class="item${i === palette.sel ? ' sel' : ''}" data-i="${i}">${palette.opts.render(it)}</div>`)
    .join('');
}

function movePalette(d) {
  if (!palette.items.length) return;
  palette.sel = (palette.sel + d + palette.items.length) % palette.items.length;
  palette.list.querySelectorAll('.item').forEach((el, i) => el.classList.toggle('sel', i === palette.sel));
  palette.list.children[palette.sel].scrollIntoView({ block: 'nearest' });
}

function acceptPalette(i = palette.sel, toSide = false) {
  const it = palette.items[i];
  const opts = palette.opts;
  closePalette();
  if (it != null && opts) opts.accept(it, toSide);
}

let paletteTimer = null;
palette.input.addEventListener('input', () => {
  clearTimeout(paletteTimer);
  paletteTimer = setTimeout(() => {
    paletteTimer = null;
    refreshPalette();
  }, 50);
});
palette.input.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowDown' || (e.ctrlKey && e.key === 'n')) { e.preventDefault(); movePalette(1); }
  else if (e.key === 'ArrowUp' || (e.ctrlKey && e.key === 'p')) { e.preventDefault(); movePalette(-1); }
  else if (e.key === 'Enter') {
    e.preventDefault();
    const side = e.metaKey;
    if (paletteTimer) {
      // 入力直後で検索がまだ走っていなければ、最新の結果で確定する
      clearTimeout(paletteTimer);
      paletteTimer = null;
      refreshPalette().then(() => acceptPalette(0, side));
    } else acceptPalette(palette.sel, side);
  } else if (e.key === 'Escape') { e.preventDefault(); closePalette(); }
});
palette.list.addEventListener('click', (e) => {
  const it = e.target.closest('.item');
  if (it) acceptPalette(Number(it.dataset.i), e.metaKey || e.altKey);
});
palette.el.addEventListener('mousedown', (e) => {
  if (e.target === palette.el) closePalette();
});

function needIndex(res) {
  if (!res.ready && palette.opts) palette.opts.emptyText = '索引を作成中です…';
  return res.items;
}

function openDef(d, side) {
  const opts = { line: d.line, col: d.col, len: d.name.length, pin: true };
  return side ? openToSide(d.path, opts) : openIn(state.active, d.path, opts);
}

function quickOpen() {
  if (!state.ws) return;
  openPalette({
    placeholder: 'ファイル名で検索（⌘Enterで右側に開く）',
    query: async (q) => needIndex(await invoke('search_files', { query: q })),
    render: renderPath,
    accept: (rel, side) => (side ? openToSide(rel, { pin: true }) : openIn(state.active, rel, { pin: true })),
  });
}

function symbolSearch() {
  if (!state.ws) return;
  const sel = window.getSelection().toString().trim();
  openPalette({
    placeholder: 'シンボル名で検索（関数・クラス・型など）',
    value: /^[\p{L}\p{N}_$]+$/u.test(sel) ? sel : '',
    query: async (q) => (q ? needIndex(await invoke('search_symbols', { query: q })) : []),
    render: renderDef,
    accept: openDef,
  });
}

function gotoLine() {
  const pane = state.active;
  const tab = pane && pane.tab;
  if (!tab || tab.view.binary) return;
  const max = tab.view.lines.length;
  openPalette({
    placeholder: `行番号（1〜${max}）`,
    query: async (q) => {
      const n = parseInt(q, 10);
      return n >= 1 && n <= max ? [n] : [];
    },
    render: (n) => `<div class="t">${n} 行目へ移動</div>`,
    accept: (n) => openIn(pane, tab.rel, { line: n - 1 }),
  });
}

/* ---------- ファイル内検索 ---------- */

const finder = { bar: $('findbar'), input: $('find-input'), count: $('find-count'), hits: [], idx: -1, pane: null };

function openFind() {
  const pane = state.active;
  const tab = pane && pane.tab;
  if (!tab || tab.mode !== 'code' || tab.view.binary) return;
  if (finder.pane !== pane) {
    closeFind();
    pane.body.appendChild(finder.bar);
    finder.pane = pane;
  }
  finder.bar.hidden = false;
  const sel = window.getSelection().toString();
  if (sel && !sel.includes('\n')) finder.input.value = sel;
  finder.input.focus();
  finder.input.select();
  runFind();
}

function closeFind() {
  finder.bar.hidden = true;
  finder.hits = [];
  finder.pane = null;
  if (window.CSS && CSS.highlights) {
    CSS.highlights.delete('find');
    CSS.highlights.delete('find-current');
  }
}

function lineTexts(pane) {
  const tab = pane.tab;
  if (!tab.lineText) {
    tab.lineText = [];
    for (const chunk of pane.code.children) {
      for (const l of chunk.children) tab.lineText.push(l.textContent);
    }
  }
  return tab.lineText;
}

function runFind() {
  const pane = finder.pane;
  const q = finder.input.value;
  finder.hits = [];
  finder.idx = -1;
  if (CSS.highlights) {
    CSS.highlights.delete('find');
    CSS.highlights.delete('find-current');
  }
  if (!pane || !q) {
    finder.count.textContent = '';
    return;
  }
  // 小文字だけなら大文字小文字を区別しない
  const ci = q === q.toLowerCase();
  const needle = ci ? q.toLowerCase() : q;
  const texts = lineTexts(pane);
  const LIMIT = 20000;
  for (let i = 0; i < texts.length && finder.hits.length < LIMIT; i++) {
    const t = ci ? texts[i].toLowerCase() : texts[i];
    let p = t.indexOf(needle);
    while (p !== -1 && finder.hits.length < LIMIT) {
      finder.hits.push([i, p, p + q.length]);
      p = t.indexOf(needle, p + Math.max(1, needle.length));
    }
  }
  if (CSS.highlights && finder.hits.length) {
    const ranges = finder.hits.slice(0, 5000).map(([l, s, e]) => rangeIn(lineEl(pane, l), s, e));
    CSS.highlights.set('find', new Highlight(...ranges));
  }
  // 現在表示している位置以降の最初の一致へ
  const top = Math.max(0, Math.floor((pane.code.scrollTop - PAD_TOP) / LH));
  const first = finder.hits.findIndex(([l]) => l >= top);
  stepFind(0, first === -1 ? 0 : first);
}

function stepFind(d, absolute) {
  const pane = finder.pane;
  const n = finder.hits.length;
  if (!pane || !n) {
    finder.count.textContent = finder.input.value ? '0 件' : '';
    return;
  }
  finder.idx = absolute != null ? absolute : (finder.idx + d + n) % n;
  const [l, s, e] = finder.hits[finder.idx];
  finder.count.textContent = `${finder.idx + 1} / ${n}${n >= 20000 ? '+' : ''}`;
  const top = PAD_TOP + l * LH;
  const view = pane.code.clientHeight;
  if (top < pane.code.scrollTop || top > pane.code.scrollTop + view - LH * 2) {
    pane.code.scrollTop = Math.max(0, top - view / 3);
  }
  const r = rangeIn(lineEl(pane, l), s, e);
  if (CSS.highlights) CSS.highlights.set('find-current', new Highlight(r));
  ensureVisibleX(pane, r);
}

let findTimer = null;
finder.input.addEventListener('input', () => {
  clearTimeout(findTimer);
  findTimer = setTimeout(runFind, 80);
});
finder.input.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); stepFind(e.shiftKey ? -1 : 1); }
  else if (e.key === 'Escape') {
    e.preventDefault();
    const pane = finder.pane;
    closeFind();
    if (pane) pane.code.focus();
  }
});
$('find-next').addEventListener('click', () => stepFind(1));
$('find-prev').addEventListener('click', () => stepFind(-1));
$('find-close').addEventListener('click', closeFind);

/* ---------- キー操作など ---------- */

document.addEventListener('keydown', (e) => {
  document.body.classList.toggle('meta', e.metaKey);
  if (!palette.el.hidden) return;
  const k = e.key.toLowerCase();
  const pane = state.active;
  if (e.ctrlKey && e.key === 'Tab') {
    e.preventDefault();
    cycleTab(e.shiftKey ? -1 : 1);
    return;
  }
  if (e.metaKey && !e.ctrlKey) {
    // ⌘⇧[ / ⌘⇧] は Shift で key が変わるので code で見る
    if (e.shiftKey && (e.code === 'BracketLeft' || e.code === 'BracketRight')) {
      e.preventDefault();
      cycleTab(e.code === 'BracketLeft' ? -1 : 1);
    } else if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      cycleTab(e.key === 'ArrowLeft' ? -1 : 1);
    } else if (e.altKey) {
      return;
    } else if (/^[1-9]$/.test(e.key)) {
      e.preventDefault();
      setActivePane(state.panes[Number(e.key) - 1]);
      if (state.active && state.active.tab && state.active.tab.mode === 'code') state.active.code.focus();
    } else if (k === 'o') { e.preventDefault(); pickFolder(); }
    else if (k === 'p') { e.preventDefault(); quickOpen(); }
    else if (k === 't' && e.shiftKey) { e.preventDefault(); reopenClosed(); }
    else if (k === 't') { e.preventDefault(); symbolSearch(); }
    else if (k === 'w' && !e.shiftKey) {
      e.preventDefault();
      if (pane && pane.tab) closeTab(pane, pane.tab);
      else if (pane && state.panes.length > 1) removePane(pane);
    } else if (e.key === '\\') { e.preventDefault(); splitRight(); }
    else if (k === 'f') { e.preventDefault(); openFind(); }
    else if (k === 'l') { e.preventDefault(); gotoLine(); }
    else if (k === 'g') { e.preventDefault(); stepFind(e.shiftKey ? -1 : 1); }
    else if (e.key === '[') { e.preventDefault(); back(); }
    else if (e.key === ']') { e.preventDefault(); forward(); }
    else if (k === 'v' && e.shiftKey) {
      e.preventDefault();
      if (pane && pane.tab && pane.tab.view.preview) pane.setMode(pane.tab.mode === 'code' ? 'preview' : 'code');
    } else if (k === 'r') {
      e.preventDefault();
      if (pane && pane.tab) {
        pane.saveScroll();
        const t = pane.tab;
        showIn(pane, t.rel, { reload: true, mode: t.mode, scrollTop: t.scrollTop, scrollLeft: t.scrollLeft });
      }
    }
  } else if (e.key === 'F12') {
    e.preventDefault();
    gotoDefinition(wordFromSelection(), e.altKey);
  } else if (e.key === 'Escape') {
    closeFind();
  }
});
document.addEventListener('keyup', (e) => document.body.classList.toggle('meta', e.metaKey));
window.addEventListener('blur', () => {
  document.body.classList.remove('meta');
  // プレビューのiframeをクリックしたときは、そのペインを操作対象にする
  setTimeout(() => {
    const a = document.activeElement;
    if (a && a.tagName === 'IFRAME') setActivePane(state.panes.find((p) => p.preview === a));
  });
});
// マウスの戻る・進むボタン
window.addEventListener('mouseup', (e) => {
  if (e.button === 3) { e.preventDefault(); back(); }
  else if (e.button === 4) { e.preventDefault(); forward(); }
});

els.back.addEventListener('click', back);
els.forward.addEventListener('click', forward);
$('btn-open').addEventListener('click', pickFolder);
$('btn-open-2').addEventListener('click', pickFolder);
els.toggle.addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (b && state.active) state.active.setMode(b.dataset.mode);
});

// サイドバーの幅を変える
(() => {
  const sp = $('splitter');
  const sb = $('sidebar');
  sp.addEventListener('mousedown', (e) => {
    e.preventDefault();
    sp.classList.add('drag');
    const startX = e.clientX;
    const startW = sb.offsetWidth;
    const move = (ev) => (sb.style.width = `${Math.max(140, Math.min(700, startW + ev.clientX - startX))}px`);
    const up = () => {
      sp.classList.remove('drag');
      window.removeEventListener('mousemove', move);
      window.removeEventListener('mouseup', up);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', up);
  });
})();

(async () => {
  const initial = await invoke('initial_path');
  if (initial) await openPath(initial.path, initial.line);
})();
