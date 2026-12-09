//! フォルダ全体の定義（関数・クラス・型など）の名前索引。
//! tree-sitterのtagsクエリで定義を抜き出し、名前で引けるようにする。
//! 意味解析はしないので、同名の定義が複数あれば候補をすべて返す。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use ignore::{DirEntry, ParallelVisitor, ParallelVisitorBuilder, WalkBuilder, WalkState};
use serde::Serialize;
pub use tree_sitter_tags::TagsContext;

use crate::lang::lang_for_path;
use crate::resolve::{ModPath, Tier};

/// 索引に含めるファイルの上限サイズ。生成コードや圧縮済みJSを避ける。
const MAX_INDEX_BYTES: u64 = 1024 * 1024;
/// クイックオープン用に保持するファイル数の上限
const MAX_FILES: usize = 300_000;

#[derive(Debug, Clone, Serialize)]
pub struct Def {
    pub name: String,
    /// ルートからの相対パス（区切りは `/`）
    pub path: String,
    /// 0始まりの行番号
    pub line: u32,
    /// 行内のUTF-16オフセット（フロントエンドのJS文字列と揃える）
    pub col: u32,
    pub kind: String,
    /// 定義がある行の内容（一覧表示用）
    pub text: String,
}

#[derive(Default)]
pub struct Index {
    pub root: PathBuf,
    pub files: Vec<String>,
    defs: HashMap<String, Vec<Def>>,
    def_count: usize,
}

pub fn rel_path(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Vec<&str> = rel.iter().filter_map(|p| p.to_str()).collect();
    Some(parts.join("/"))
}

/// ルート配下のファイル走査。`.gitignore` を尊重し、`.git` は除く。
pub fn walker(root: &Path) -> WalkBuilder {
    let mut b = WalkBuilder::new(root);
    b.hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .filter_entry(|e| e.file_name() != ".git");
    b
}

/// 1ファイルから定義を抜き出す
pub fn extract_defs(ctx: &mut TagsContext, root: &Path, path: &Path, src: &[u8]) -> Vec<Def> {
    let Some(config) = lang_for_path(path).and_then(|l| l.tags_config()) else {
        return Vec::new();
    };
    let Some(rel) = rel_path(root, path) else {
        return Vec::new();
    };
    let Ok((tags, _)) = ctx.generate_tags(config, src, None) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for tag in tags.flatten() {
        if !tag.is_definition {
            continue;
        }
        let Ok(name) = std::str::from_utf8(&src[tag.name_range.clone()]) else {
            continue;
        };
        let text = String::from_utf8_lossy(&src[tag.line_range.clone()]);
        let text: String = text.trim().chars().take(200).collect();
        out.push(Def {
            name: name.to_string(),
            path: rel.clone(),
            line: tag.span.start.row as u32,
            col: tag.utf16_column_range.start as u32,
            kind: config.syntax_type_name(tag.syntax_type_id).to_string(),
            text,
        });
    }
    out
}

impl Index {
    /// フォルダを並列に走査して索引を作る。`cancel` が立ったら途中で打ち切る。
    pub fn build(root: &Path, cancel: &AtomicBool) -> Index {
        let files = Mutex::new(Vec::<String>::new());
        let defs = Mutex::new(Vec::<Def>::new());
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(8);

        let mut builder = VisitorBuilder {
            root,
            cancel,
            files: &files,
            defs: &defs,
        };
        walker(root)
            .threads(threads)
            .build_parallel()
            .visit(&mut builder);

        let mut files = files.into_inner().unwrap();
        files.sort();
        files.truncate(MAX_FILES);
        let mut index = Index {
            root: root.to_path_buf(),
            files,
            ..Default::default()
        };
        for d in defs.into_inner().unwrap() {
            index.insert(d);
        }
        index
    }

    fn insert(&mut self, d: Def) {
        self.def_count += 1;
        self.defs.entry(d.name.clone()).or_default().push(d);
    }

    pub fn def_count(&self) -> usize {
        self.def_count
    }

    /// 1ファイル分の定義を入れ替える（ファイルを開いたときの再索引用）
    pub fn update_file(&mut self, rel: &str, src: &[u8]) {
        for list in self.defs.values_mut() {
            let before = list.len();
            list.retain(|d| d.path != rel);
            self.def_count -= before - list.len();
        }
        self.defs.retain(|_, v| !v.is_empty());
        let path = self.root.join(rel);
        let mut ctx = TagsContext::new();
        for d in extract_defs(&mut ctx, &self.root, &path, src) {
            self.insert(d);
        }
    }

    /// 名前に一致する定義を、呼び出し元ファイルに近い順で返す
    pub fn find(&self, name: &str, from: &str) -> Vec<Def> {
        self.find_ranked(name, from, None, &[]).into_iter().map(|(_, d)| d).collect()
    }

    /// 名前に一致する定義を順位の区分つきで返す。
    /// import元に当たるもの > 同じファイル > importしているファイル > 同じ言語（ディレクトリが近い順） > 他の言語
    pub fn find_ranked(&self, name: &str, from: &str, hint: Option<&ModPath>, imports: &[ModPath]) -> Vec<(Tier, Def)> {
        let Some(list) = self.defs.get(name) else {
            return Vec::new();
        };
        let from_dir = from.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let from_lang = lang_for_path(Path::new(from)).map(|l| l.id);
        let rank = |d: &Def| -> (Tier, u32) {
            let dir = d.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            let lang = lang_for_path(Path::new(&d.path)).map(|l| l.id);
            let dist = common_prefix_penalty(dir, from_dir);
            if hint.is_some_and(|h| h.matches(&d.path)) {
                (Tier::Hint, dist)
            } else if d.path == from {
                (Tier::SameFile, 0)
            } else if lang == from_lang && imports.iter().any(|m| m.matches(&d.path)) {
                (Tier::Imported, dist)
            } else if lang == from_lang {
                (Tier::SameLang, dist)
            } else {
                (Tier::OtherLang, dist)
            }
        };
        let mut out: Vec<((Tier, u32), Def)> = list.iter().map(|d| (rank(d), d.clone())).collect();
        out.sort_by(|a, b| (a.0, &a.1.path, a.1.line).cmp(&(b.0, &b.1.path, b.1.line)));
        out.into_iter().map(|((t, _), d)| (t, d)).collect()
    }

    /// シンボル名の部分一致検索（大文字小文字を区別しない）
    pub fn search_symbols(&self, query: &str, limit: usize) -> Vec<Def> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(u32, &Def)> = Vec::new();
        for (name, list) in &self.defs {
            let lower = name.to_lowercase();
            let rank = if lower == q {
                0
            } else if lower.starts_with(&q) {
                1
            } else if lower.contains(&q) {
                2
            } else {
                continue;
            };
            for d in list {
                hits.push((rank, d));
            }
        }
        hits.sort_by(|a, b| {
            (a.0, a.1.name.len(), &a.1.name, &a.1.path).cmp(&(b.0, b.1.name.len(), &b.1.name, &b.1.path))
        });
        hits.into_iter().take(limit).map(|(_, d)| d.clone()).collect()
    }

    /// ファイルパスのあいまい検索（文字が順に含まれていれば一致）
    pub fn search_files(&self, query: &str, limit: usize) -> Vec<String> {
        let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        if q.is_empty() {
            return self.files.iter().take(limit).cloned().collect();
        }
        let mut hits: Vec<(i64, &String)> = self
            .files
            .iter()
            .filter_map(|f| fuzzy_score(&q, f).map(|s| (s, f)))
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
        hits.into_iter().take(limit).map(|(_, f)| f.clone()).collect()
    }
}

struct VisitorBuilder<'s> {
    root: &'s Path,
    cancel: &'s AtomicBool,
    files: &'s Mutex<Vec<String>>,
    defs: &'s Mutex<Vec<Def>>,
}

impl<'s> ParallelVisitorBuilder<'s> for VisitorBuilder<'s> {
    fn build(&mut self) -> Box<dyn ParallelVisitor + 's> {
        Box::new(Visitor {
            root: self.root,
            cancel: self.cancel,
            files: self.files,
            defs: self.defs,
            local_files: Vec::new(),
            local_defs: Vec::new(),
            ctx: TagsContext::new(),
        })
    }
}

/// 走査スレッドごとの作業状態。終了時（drop）に結果を共有の一覧へ書き戻す。
struct Visitor<'s> {
    root: &'s Path,
    cancel: &'s AtomicBool,
    files: &'s Mutex<Vec<String>>,
    defs: &'s Mutex<Vec<Def>>,
    local_files: Vec<String>,
    local_defs: Vec<Def>,
    ctx: TagsContext,
}

impl ParallelVisitor for Visitor<'_> {
    fn visit(&mut self, entry: Result<DirEntry, ignore::Error>) -> WalkState {
        if self.cancel.load(Ordering::Relaxed) {
            return WalkState::Quit;
        }
        let Ok(entry) = entry else {
            return WalkState::Continue;
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            return WalkState::Continue;
        }
        let path = entry.path();
        if let Some(rel) = rel_path(self.root, path) {
            self.local_files.push(rel);
        }
        let small = entry
            .metadata()
            .map(|m| m.len() <= MAX_INDEX_BYTES)
            .unwrap_or(false);
        if small && lang_for_path(path).is_some_and(|l| l.has_tags()) {
            if let Ok(src) = std::fs::read(path) {
                let defs = extract_defs(&mut self.ctx, self.root, path, &src);
                self.local_defs.extend(defs);
            }
        }
        WalkState::Continue
    }
}

impl Drop for Visitor<'_> {
    fn drop(&mut self) {
        self.files.lock().unwrap().append(&mut self.local_files);
        self.defs.lock().unwrap().append(&mut self.local_defs);
    }
}

/// ディレクトリが遠いほど大きくなる値
fn common_prefix_penalty(a: &str, b: &str) -> u32 {
    let a: Vec<&str> = a.split('/').collect();
    let b: Vec<&str> = b.split('/').collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    ((a.len() - common) + (b.len() - common)) as u32
}

/// 簡易あいまい一致。ファイル名部分での一致や連続一致を高く評価する。
fn fuzzy_score(q: &[char], path: &str) -> Option<i64> {
    let lower: Vec<char> = path.to_lowercase().chars().collect();
    let name_start = lower.iter().rposition(|&c| c == '/').map(|i| i + 1).unwrap_or(0);
    let mut score: i64 = 0;
    let mut qi = 0;
    let mut prev: Option<usize> = None;
    for (i, &c) in lower.iter().enumerate() {
        if qi < q.len() && c == q[qi] {
            score += 1;
            if prev == Some(i.wrapping_sub(1)) {
                score += 5;
            }
            if i >= name_start {
                score += 3;
            }
            if i == 0 || matches!(lower[i - 1], '/' | '_' | '-' | '.') {
                score += 4;
            }
            prev = Some(i);
            qi += 1;
        }
    }
    if qi == q.len() {
        Some(score * 10 - lower.len() as i64 / 4)
    } else {
        None
    }
}
