#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod preview;

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use cv_core::index::{extract_defs, walker, TagsContext};
use cv_core::resolve::{lookup, DefLookup, MAX_RESOLVE_BYTES};
use cv_core::{highlight_lines, lang_for_path, Def, Index};
use serde::Serialize;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;

/// これより大きいファイルは先頭だけ表示する
const MAX_VIEW_BYTES: usize = 5 * 1024 * 1024;

pub struct Workspace {
    pub root: PathBuf,
    index: RwLock<Option<Index>>,
    cancel: AtomicBool,
}

impl Workspace {
    /// ルートからの相対パスを実パスに変換する。ルートの外を指すものは拒否する。
    pub fn resolve(&self, rel: &str) -> Option<PathBuf> {
        let rel = Path::new(rel);
        if rel
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return None;
        }
        let full = self.root.join(rel).canonicalize().ok()?;
        full.starts_with(&self.root).then_some(full)
    }
}

#[derive(Default)]
pub struct AppState {
    workspace: Mutex<Option<Arc<Workspace>>>,
    initial_path: Mutex<Option<String>>,
}

impl AppState {
    pub fn workspace(&self) -> Option<Arc<Workspace>> {
        self.workspace.lock().unwrap().clone()
    }
}

type CmdResult<T> = Result<T, String>;

fn current(state: &State<AppState>) -> CmdResult<Arc<Workspace>> {
    state.workspace().ok_or_else(|| "フォルダが開かれていません".to_string())
}

#[derive(Serialize)]
struct Opened {
    root: String,
    name: String,
    /// ファイルを指定して開いたときの、そのファイルの相対パス
    file: Option<String>,
}

#[derive(Serialize, Clone)]
struct IndexStatus {
    root: String,
    ready: bool,
    files: usize,
    defs: usize,
    millis: u128,
}

#[tauri::command]
fn initial_path(state: State<AppState>) -> Option<String> {
    state.initial_path.lock().unwrap().take()
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    let picked = app.dialog().file().blocking_pick_folder()?;
    picked.into_path().ok().map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn open_path(app: AppHandle, state: State<'_, AppState>, path: String) -> CmdResult<Opened> {
    let path = PathBuf::from(&path)
        .canonicalize()
        .map_err(|e| format!("開けません: {e}"))?;
    let (root, file) = if path.is_dir() {
        (path, None)
    } else {
        let parent = path.parent().ok_or("親フォルダがありません")?.to_path_buf();
        // ファイルを開いた場合は、属するgitリポジトリのルートを探して開く
        let root = parent
            .ancestors()
            .find(|d| d.join(".git").exists())
            .unwrap_or(&parent)
            .to_path_buf();
        let rel = cv_core::index::rel_path(&root, &path);
        (root, rel)
    };

    let ws = Arc::new(Workspace {
        root: root.clone(),
        index: RwLock::new(None),
        cancel: AtomicBool::new(false),
    });
    if let Some(prev) = state.workspace.lock().unwrap().replace(ws.clone()) {
        prev.cancel.store(true, Ordering::Relaxed);
    }

    // 索引はバックグラウンドで作り、完了したらフロントエンドに通知する
    let root_str = root.to_string_lossy().into_owned();
    {
        let root_str = root_str.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let index = Index::build(&ws.root, &ws.cancel);
            if ws.cancel.load(Ordering::Relaxed) {
                return;
            }
            let status = IndexStatus {
                root: root_str,
                ready: true,
                files: index.files.len(),
                defs: index.def_count(),
                millis: started.elapsed().as_millis(),
            };
            *ws.index.write().unwrap() = Some(index);
            let _ = app.emit("index-status", status);
        });
    }

    Ok(Opened {
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root_str.clone()),
        root: root_str,
        file,
    })
}

#[derive(Serialize)]
struct Entry {
    name: String,
    rel: String,
    dir: bool,
}

#[tauri::command]
async fn list_dir(state: State<'_, AppState>, rel: String) -> CmdResult<Vec<Entry>> {
    let ws = current(&state)?;
    let dir = ws.resolve(&rel).ok_or("パスが不正です")?;
    let mut out: Vec<Entry> = walker(&dir)
        .max_depth(Some(1))
        .sort_by_file_name(|a, b| a.cmp(b))
        .build()
        .flatten()
        .filter(|e| e.depth() == 1)
        .filter_map(|e| {
            let rel = cv_core::index::rel_path(&ws.root, e.path())?;
            Some(Entry {
                name: e.file_name().to_string_lossy().into_owned(),
                dir: e.path().is_dir(),
                rel,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

#[derive(Serialize)]
struct FileView {
    rel: String,
    lang: Option<&'static str>,
    lines: Vec<String>,
    /// "markdown" / "html" / "image"
    preview: Option<&'static str>,
    binary: bool,
    size: u64,
    truncated: bool,
}

fn preview_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" | "mdx" => Some("markdown"),
        "html" | "htm" | "xhtml" => Some("html"),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp" | "avif" => Some("image"),
        _ => None,
    }
}

#[tauri::command]
async fn read_file(state: State<'_, AppState>, rel: String) -> CmdResult<FileView> {
    let ws = current(&state)?;
    let path = ws.resolve(&rel).ok_or("パスが不正です")?;
    let bytes = std::fs::read(&path).map_err(|e| format!("読み込めません: {e}"))?;
    let size = bytes.len() as u64;
    let preview = preview_kind(&path);
    let binary = bytes[..bytes.len().min(8000)].contains(&0);
    if binary {
        return Ok(FileView {
            rel,
            lang: None,
            lines: Vec::new(),
            preview: preview.filter(|p| *p == "image"),
            binary,
            size,
            truncated: false,
        });
    }

    let truncated = bytes.len() > MAX_VIEW_BYTES;
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_VIEW_BYTES)]);
    let lang = lang_for_path(&path);

    // 開いたファイルは最新の内容で索引を更新しておく
    if !truncated && lang.is_some_and(|l| l.has_tags()) {
        if let Some(index) = ws.index.write().unwrap().as_mut() {
            index.update_file(&rel, text.as_bytes());
        }
    }

    Ok(FileView {
        lines: highlight_lines(lang, &text),
        lang: lang.map(|l| l.id),
        preview,
        binary,
        size,
        truncated,
        rel,
    })
}

#[derive(Serialize)]
struct Lookup<T> {
    ready: bool,
    items: Vec<T>,
}

/// `line` と `col`（UTF-16）はクリックした単語の位置。分かれば、そのファイルを解析して
/// ローカル変数やimportを手がかりに候補を絞る。
#[tauri::command]
async fn find_definition(
    state: State<'_, AppState>,
    name: String,
    from: String,
    line: Option<u32>,
    col: Option<u32>,
) -> CmdResult<DefLookup> {
    let ws = current(&state)?;
    let pos = line.zip(col);
    let src = pos.and_then(|_| {
        let path = ws.resolve(&from)?;
        let small = std::fs::metadata(&path).ok()?.len() <= MAX_RESOLVE_BYTES as u64;
        small.then(|| std::fs::read_to_string(&path).ok()).flatten()
    });
    let guard = ws.index.read().unwrap();
    Ok(lookup(guard.as_ref(), &from, src.as_deref(), &name, pos))
}

#[tauri::command]
async fn search_files(state: State<'_, AppState>, query: String) -> CmdResult<Lookup<String>> {
    let ws = current(&state)?;
    let guard = ws.index.read().unwrap();
    Ok(match guard.as_ref() {
        Some(index) => Lookup {
            ready: true,
            items: index.search_files(&query, 80),
        },
        None => Lookup {
            ready: false,
            items: Vec::new(),
        },
    })
}

#[tauri::command]
async fn search_symbols(state: State<'_, AppState>, query: String) -> CmdResult<Lookup<Def>> {
    let ws = current(&state)?;
    let guard = ws.index.read().unwrap();
    Ok(match guard.as_ref() {
        Some(index) => Lookup {
            ready: true,
            items: index.search_symbols(&query, 80),
        },
        None => Lookup {
            ready: false,
            items: Vec::new(),
        },
    })
}

/// 現在のファイルの定義一覧（アウトライン）
#[tauri::command]
async fn file_outline(state: State<'_, AppState>, rel: String) -> CmdResult<Vec<Def>> {
    let ws = current(&state)?;
    let path = ws.resolve(&rel).ok_or("パスが不正です")?;
    if !lang_for_path(&path).is_some_and(|l| l.has_tags()) {
        return Ok(Vec::new());
    }
    let src = std::fs::read(&path).map_err(|e| e.to_string())?;
    if src.len() > MAX_VIEW_BYTES {
        return Ok(Vec::new());
    }
    let mut ctx = TagsContext::new();
    let mut defs = extract_defs(&mut ctx, &ws.root, &path, &src);
    defs.sort_by_key(|d| d.line);
    Ok(defs)
}

/// macOS標準メニューから「ウィンドウを閉じる」の⌘Wを外したメニュー。⌘Wは画面側でタブを閉じるのに使う。
fn app_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let app_menu = SubmenuBuilder::new(app, "Code Viewer")
        .about(None)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;
    let edit = SubmenuBuilder::new(app, "編集")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let close = MenuItemBuilder::with_id("close-window", "ウィンドウを閉じる")
        .accelerator("CmdOrCtrl+Shift+W")
        .build(app)?;
    let window = SubmenuBuilder::new(app, "ウィンドウ")
        .minimize()
        .maximize()
        .fullscreen()
        .separator()
        .item(&close)
        .build()?;
    MenuBuilder::new(app).items(&[&app_menu, &edit, &window]).build()
}

fn main() {
    let state = AppState::default();
    *state.initial_path.lock().unwrap() = std::env::args().nth(1);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .menu(app_menu)
        .on_menu_event(|app, event| {
            if event.id() == "close-window" {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.close();
                }
            }
        })
        .register_asynchronous_uri_scheme_protocol("cvfile", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                let ws = app.state::<AppState>().workspace();
                responder.respond(preview::respond(ws.as_deref(), &request));
            });
        })
        .register_asynchronous_uri_scheme_protocol("cvasset", |_ctx, request, responder| {
            std::thread::spawn(move || responder.respond(preview::respond_asset(&request)));
        })
        .invoke_handler(tauri::generate_handler![
            initial_path,
            pick_folder,
            open_path,
            list_dir,
            read_file,
            find_definition,
            search_files,
            search_symbols,
            file_outline,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run app");
}
