'use strict';

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

// プレビューのURL。開発用スタブ（ブラウザでの画面確認）でのみ差し替える
const PREVIEW_BASE = window.__CV_PREVIEW_BASE__ || "cvfile://localhost/";
const CHUNK = 500; // content-visibility をかける行のまとまり
const LH = 20; // 1行の高さ(px)。style.css の --lh と揃える
const PAD_TOP = 6; // #code の上余白

const $ = (id) => document.getElementById(id);
const els = {
  tree: $('tree'),
  outline: $('outline'),
  code: $('code'),
  preview: $('preview'),
  message: $('message'),
  welcome: $('welcome'),
  crumbs: $('crumbs'),
  status: $('index-status'),
  toggle: $('view-toggle'),
  back: $('btn-back'),
  forward: $('btn-forward'),
  content: $('content'),
};

const state = {
  ws: null, // { root, name }
  cur: null, // { rel, view, mode }
  back: [],
  fwd: [],
  indexReady: false,
  mdMode: 'preview',
  expanded: new Map(), // rel -> 子要素のコンテナ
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

/* ---------- フォルダを開く ---------- */

async function pickFolder() {
  const path = await invoke('pick_folder');
  if (path) await openPath(path);
}

async function openPath(path) {
  let res;
  try {
    res = await invoke('open_path', { path });
  } catch (e) {
    toast(String(e));
    return;
  }
  state.ws = res;
  state.cur = null;
  state.back = [];
  state.fwd = [];
  state.indexReady = false;
  state.expanded.clear();
  document.title = `${res.name} — Code Viewer`;
  els.status.textContent = '索引を作成中…';
  els.tree.innerHTML = '';
  els.outline.innerHTML = '';
  await renderDir(els.tree, '', 0);
  updateNav();
  if (res.file) {
    await openFile(res.file, { push: false });
  } else {
    showPane('message');
    els.message.textContent = 'ファイルを選択してください（⌘P で検索）';
    els.crumbs.innerHTML = `<b>${esc(res.name)}</b>`;
  }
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
      node.addEventListener('click', () => openFile(ent.rel));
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

/* ---------- 表示切替 ---------- */

function showPane(which) {
  els.welcome.hidden = true;
  els.code.hidden = which !== 'code';
  els.preview.hidden = which !== 'preview';
  els.message.hidden = which !== 'message';
  const img = $('image-view');
  if (img) img.hidden = which !== 'image';
}

function renderCrumbs(rel) {
  const parts = rel.split('/');
  const last = parts.pop();
  els.crumbs.innerHTML =
    esc([state.ws.name, ...parts].join(' / ')) + ' / <b>' + esc(last) + '</b>';
  els.crumbs.title = rel;
}

function setMode(mode) {
  const cur = state.cur;
  if (!cur) return;
  const kind = cur.view.preview;
  if (mode === 'preview' && !kind) return;
  cur.mode = mode;
  if (kind === 'markdown') state.mdMode = mode;
  els.toggle.hidden = !kind || kind === 'image' || cur.view.binary;
  els.toggle.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.mode === mode));
  closeFind();

  if (mode === 'code') {
    showPane('code');
    return;
  }
  const src = `${PREVIEW_BASE}${encodeRel(cur.rel)}?t=${Date.now()}`;
  if (kind === 'image') {
    let box = $('image-view');
    if (!box) {
      box = document.createElement('div');
      box.id = 'image-view';
      els.content.appendChild(box);
    }
    box.innerHTML = `<img src="${esc(src)}" alt="">`;
    showPane('image');
    return;
  }
  // Markdownはスクリプトを動かさない。HTMLは動かすが、アプリ本体とは別オリジンに隔離する
  // allow-same-origin は付けない（付けるとプレビュー中のページがフォルダ内の任意のファイルを読めてしまう）
  els.preview.setAttribute('sandbox', kind === 'html' ? 'allow-scripts allow-forms allow-modals' : '');
  els.preview.src = src;
  showPane('preview');
}

/* ---------- ファイルを開く・履歴 ---------- */

function topLine() {
  return Math.max(0, Math.floor((els.code.scrollTop - PAD_TOP) / LH));
}

function currentLoc() {
  const c = state.cur;
  if (!c) return null;
  return { rel: c.rel, scrollTop: els.code.scrollTop, scrollLeft: els.code.scrollLeft, mode: c.mode };
}

function updateNav() {
  els.back.disabled = state.back.length === 0;
  els.forward.disabled = state.fwd.length === 0;
}

/**
 * ファイルを開く。
 * opts.line / opts.col / opts.len で位置と強調する範囲を指定できる。
 * opts.push=false なら履歴に積まない。
 */
async function openFile(rel, opts = {}) {
  const { push = true } = opts;
  const here = currentLoc();
  if (push && here && !(here.rel === rel && opts.line == null)) {
    state.back.push(here);
    state.fwd = [];
  }
  await load(rel, opts);
  updateNav();
}

async function load(rel, opts = {}) {
  if (!state.cur || state.cur.rel !== rel || opts.reload) {
    let view;
    try {
      view = await invoke('read_file', { rel });
    } catch (e) {
      toast(String(e));
      return;
    }
    const kind = view.preview;
    const mode = opts.mode || (kind === 'image' ? 'preview' : kind === 'markdown' ? state.mdMode : 'code');
    state.cur = { rel, view, mode, lineText: null };
    renderCrumbs(rel);
    revealInTree(rel);
    renderView(view);
    setMode(view.binary && kind !== 'image' ? 'code' : mode);
    loadOutline(rel);
  } else if (opts.mode && opts.mode !== state.cur.mode) {
    setMode(opts.mode);
  }

  if (opts.line != null) {
    if (state.cur.mode !== 'code') setMode('code');
    scrollToLine(opts.line, opts.col, opts.len);
  } else if (opts.scrollTop != null) {
    els.code.scrollTop = opts.scrollTop;
    els.code.scrollLeft = opts.scrollLeft || 0;
  } else if (!opts.reload) {
    els.code.scrollTop = 0;
    els.code.scrollLeft = 0;
  }
}

function renderView(view) {
  clearMarks();
  if (view.binary) {
    els.code.innerHTML = `<div style="padding:40px;color:var(--muted)">バイナリファイルのため表示できません（${view.size.toLocaleString()} バイト）</div>`;
    return;
  }
  const lines = view.lines;
  els.code.style.setProperty('--gutter', `${String(lines.length).length}ch`);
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
  els.code.innerHTML = parts.join('');
}

function back() {
  if (!state.back.length) return;
  const here = currentLoc();
  if (here) state.fwd.push(here);
  const to = state.back.pop();
  load(to.rel, { scrollTop: to.scrollTop, scrollLeft: to.scrollLeft, mode: to.mode }).then(updateNav);
}

function forward() {
  if (!state.fwd.length) return;
  const here = currentLoc();
  if (here) state.back.push(here);
  const to = state.fwd.pop();
  load(to.rel, { scrollTop: to.scrollTop, scrollLeft: to.scrollLeft, mode: to.mode }).then(updateNav);
}

/* ---------- 行・文字位置 ---------- */

function lineEl(n) {
  const chunk = els.code.children[Math.floor(n / CHUNK)];
  return chunk && chunk.children[n % CHUNK];
}

function lineIndexOf(el) {
  const chunk = el.parentElement;
  const ci = Array.prototype.indexOf.call(els.code.children, chunk);
  return ci * CHUNK + Array.prototype.indexOf.call(chunk.children, el);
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

function clearMarks() {
  els.code.querySelectorAll('.L.hit').forEach((e) => e.classList.remove('hit'));
  if (window.CSS && CSS.highlights) {
    CSS.highlights.delete('target');
    CSS.highlights.delete('find');
    CSS.highlights.delete('find-current');
  }
}

function scrollToLine(n, col, len) {
  const el = lineEl(n);
  if (!el) return;
  clearMarks();
  const top = PAD_TOP + n * LH;
  const view = els.code.clientHeight;
  if (top < els.code.scrollTop || top > els.code.scrollTop + view - LH * 2) {
    els.code.scrollTop = Math.max(0, top - view / 3);
  }
  el.classList.add('hit');
  if (col != null && len && CSS.highlights) {
    const r = rangeIn(el, col, col + len);
    CSS.highlights.set('target', new Highlight(r));
    ensureVisibleX(r);
  } else {
    els.code.scrollLeft = 0;
  }
}

function ensureVisibleX(range) {
  requestAnimationFrame(() => {
    const rr = range.getBoundingClientRect();
    const cr = els.code.getBoundingClientRect();
    const gutter = 80;
    if (rr.right > cr.right - 20) els.code.scrollLeft += rr.right - cr.right + cr.width / 3;
    else if (rr.left < cr.left + gutter) els.code.scrollLeft = Math.max(0, els.code.scrollLeft - (cr.left + gutter - rr.left) - 40);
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
  const off = offsetInLine(line, node, r.startOffset);
  const w = wordAt(line.textContent, off);
  return w && { ...w, line: lineIndexOf(line) };
}

function wordFromSelection() {
  const sel = window.getSelection();
  if (!sel.rangeCount) return null;
  const node = sel.anchorNode;
  if (!node || !els.code.contains(node)) return null;
  const line = (node.nodeType === 3 ? node.parentElement : node).closest('.L');
  if (!line) return null;
  const text = sel.toString().trim();
  if (text && !/\s/.test(text)) return { word: text, line: lineIndexOf(line) };
  const w = wordAt(line.textContent, offsetInLine(line, node, sel.anchorOffset));
  return w && { ...w, line: lineIndexOf(line) };
}

async function gotoDefinition(target) {
  if (!target || !state.cur) return;
  const { word, line } = target;
  const res = await invoke('find_definition', { name: word, from: state.cur.rel });
  if (!res.ready) {
    toast('索引を作成中です。少し待ってから再度お試しください');
    return;
  }
  // クリックした位置そのものが定義なら候補から外す
  const items = res.items.filter((d) => !(d.path === state.cur.rel && d.line === line));
  if (!items.length) {
    toast(res.items.length ? `ここが「${word}」の定義です` : `「${word}」の定義が見つかりません`);
    return;
  }
  const jump = (d) => openFile(d.path, { line: d.line, col: d.col, len: d.name.length });
  const sameFile = items.filter((d) => d.path === state.cur.rel);
  if (items.length === 1) return jump(items[0]);
  if (sameFile.length === 1) return jump(sameFile[0]);
  openPalette({
    placeholder: `「${word}」の定義 ${items.length} 件`,
    items,
    render: renderDef,
    accept: jump,
  });
}

els.code.addEventListener('click', (e) => {
  if (!e.metaKey) return;
  e.preventDefault();
  window.getSelection().removeAllRanges();
  gotoDefinition(wordFromPoint(e.clientX, e.clientY));
});
els.code.addEventListener('mousedown', (e) => {
  if (e.metaKey) e.preventDefault(); // ⌘クリックで選択が始まらないようにする
});

/* ---------- アウトライン ---------- */

async function loadOutline(rel) {
  els.outline.innerHTML = '';
  let defs = [];
  try {
    defs = await invoke('file_outline', { rel });
  } catch (_) {
    /* 対応していない言語 */
  }
  if (!state.cur || state.cur.rel !== rel) return;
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
    row.addEventListener('click', () => openFile(rel, { line: d.line, col: d.col, len: d.name.length }));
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
    `<span class="sub">${esc(d.path)}:${d.line + 1}</span></div><div class="sub code">${esc(d.text)}</div>`;
}

function renderPath(rel) {
  return `<div class="t"><span class="name">${esc(baseName(rel))}</span><span class="sub">${esc(dirName(rel))}</span></div>`;
}

/**
 * opts: { placeholder, items?, query?(q) => Promise<items>, render(item), accept(item), value? }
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

function acceptPalette(i = palette.sel) {
  const it = palette.items[i];
  const opts = palette.opts;
  closePalette();
  if (it && opts) opts.accept(it);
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
    if (paletteTimer) {
      // 入力直後で検索がまだ走っていなければ、最新の結果で確定する
      clearTimeout(paletteTimer);
      paletteTimer = null;
      refreshPalette().then(() => acceptPalette());
    } else acceptPalette();
  } else if (e.key === 'Escape') { e.preventDefault(); closePalette(); }
});
palette.list.addEventListener('click', (e) => {
  const it = e.target.closest('.item');
  if (it) acceptPalette(Number(it.dataset.i));
});
palette.el.addEventListener('mousedown', (e) => {
  if (e.target === palette.el) closePalette();
});

function needIndex(res) {
  if (!res.ready) palette.opts && (palette.opts.emptyText = '索引を作成中です…');
  return res.items;
}

function quickOpen() {
  if (!state.ws) return;
  openPalette({
    placeholder: 'ファイル名で検索',
    query: async (q) => needIndex(await invoke('search_files', { query: q })),
    render: renderPath,
    accept: (rel) => openFile(rel),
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
    accept: (d) => openFile(d.path, { line: d.line, col: d.col, len: d.name.length }),
  });
}

function gotoLine() {
  if (!state.cur || state.cur.view.binary) return;
  const max = state.cur.view.lines.length;
  openPalette({
    placeholder: `行番号（1〜${max}）`,
    query: async (q) => {
      const n = parseInt(q, 10);
      return n >= 1 && n <= max ? [n] : [];
    },
    render: (n) => `<div class="t">${n} 行目へ移動</div>`,
    accept: (n) => openFile(state.cur.rel, { line: n - 1 }),
  });
}

/* ---------- ファイル内検索 ---------- */

const finder = { bar: $('findbar'), input: $('find-input'), count: $('find-count'), hits: [], idx: -1 };

function openFind() {
  if (!state.cur || state.cur.mode !== 'code' || state.cur.view.binary) return;
  finder.bar.hidden = false;
  const sel = window.getSelection().toString();
  if (sel && !sel.includes('\n')) finder.input.value = sel;
  finder.input.focus();
  finder.input.select();
  runFind();
}

function closeFind() {
  if (finder.bar.hidden) return;
  finder.bar.hidden = true;
  finder.hits = [];
  if (CSS.highlights) {
    CSS.highlights.delete('find');
    CSS.highlights.delete('find-current');
  }
}

function lineTexts() {
  const cur = state.cur;
  if (!cur.lineText) {
    cur.lineText = [];
    for (const chunk of els.code.children) {
      for (const l of chunk.children) cur.lineText.push(l.textContent);
    }
  }
  return cur.lineText;
}

function runFind() {
  const q = finder.input.value;
  finder.hits = [];
  finder.idx = -1;
  if (CSS.highlights) {
    CSS.highlights.delete('find');
    CSS.highlights.delete('find-current');
  }
  if (!q) {
    finder.count.textContent = '';
    return;
  }
  // 小文字だけなら大文字小文字を区別しない
  const ci = q === q.toLowerCase();
  const needle = ci ? q.toLowerCase() : q;
  const texts = lineTexts();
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
    const ranges = finder.hits.slice(0, 5000).map(([l, s, e]) => rangeIn(lineEl(l), s, e));
    CSS.highlights.set('find', new Highlight(...ranges));
  }
  // 現在表示している位置以降の最初の一致へ
  const top = topLine();
  const first = finder.hits.findIndex(([l]) => l >= top);
  stepFind(0, first === -1 ? 0 : first);
}

function stepFind(d, absolute) {
  const n = finder.hits.length;
  if (!n) {
    finder.count.textContent = finder.input.value ? '0 件' : '';
    return;
  }
  finder.idx = absolute != null ? absolute : (finder.idx + d + n) % n;
  const [l, s, e] = finder.hits[finder.idx];
  finder.count.textContent = `${finder.idx + 1} / ${n}${n >= 20000 ? '+' : ''}`;
  const top = PAD_TOP + l * LH;
  const view = els.code.clientHeight;
  if (top < els.code.scrollTop || top > els.code.scrollTop + view - LH * 2) {
    els.code.scrollTop = Math.max(0, top - view / 3);
  }
  const r = rangeIn(lineEl(l), s, e);
  if (CSS.highlights) CSS.highlights.set('find-current', new Highlight(r));
  ensureVisibleX(r);
}

let findTimer = null;
finder.input.addEventListener('input', () => {
  clearTimeout(findTimer);
  findTimer = setTimeout(runFind, 80);
});
finder.input.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); stepFind(e.shiftKey ? -1 : 1); }
  else if (e.key === 'Escape') { e.preventDefault(); closeFind(); els.code.focus(); }
});
$('find-next').addEventListener('click', () => stepFind(1));
$('find-prev').addEventListener('click', () => stepFind(-1));
$('find-close').addEventListener('click', closeFind);

/* ---------- キー操作など ---------- */

document.addEventListener('keydown', (e) => {
  document.body.classList.toggle('meta', e.metaKey);
  if (!palette.el.hidden) return;
  const k = e.key.toLowerCase();
  if (e.metaKey && !e.altKey && !e.ctrlKey) {
    if (k === 'o') { e.preventDefault(); pickFolder(); }
    else if (k === 'p') { e.preventDefault(); quickOpen(); }
    else if (k === 't') { e.preventDefault(); symbolSearch(); }
    else if (k === 'f') { e.preventDefault(); openFind(); }
    else if (k === 'l') { e.preventDefault(); gotoLine(); }
    else if (k === 'g') { e.preventDefault(); stepFind(e.shiftKey ? -1 : 1); }
    else if (e.key === '[') { e.preventDefault(); back(); }
    else if (e.key === ']') { e.preventDefault(); forward(); }
    else if (k === 'v' && e.shiftKey) {
      e.preventDefault();
      if (state.cur && state.cur.view.preview) setMode(state.cur.mode === 'code' ? 'preview' : 'code');
    } else if (k === 'r') {
      e.preventDefault();
      if (state.cur) load(state.cur.rel, { reload: true, mode: state.cur.mode });
    }
  } else if (e.key === 'F12') {
    e.preventDefault();
    gotoDefinition(wordFromSelection());
  } else if (e.key === 'Escape') {
    closeFind();
  }
});
document.addEventListener('keyup', (e) => document.body.classList.toggle('meta', e.metaKey));
window.addEventListener('blur', () => document.body.classList.remove('meta'));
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
  if (b) setMode(b.dataset.mode);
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
  if (initial) await openPath(initial);
})();
