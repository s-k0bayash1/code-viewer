//! クリックした位置の識別子を、そのファイルだけを解析して解決する。
//!
//! - 引数・ローカル変数など、ファイル内のスコープで決まる定義はここで確定させる
//! - importした名前やモジュール修飾（`pkg.Func`、`mod::func`）は、import元のパスを
//!   手がかりとして返し、索引の候補の並べ替えに使う
//!
//! 索引には何も足さないので、索引の作成時間やメモリは変わらない。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, Parser, Query, QueryCursor};

use crate::index::{Def, Index};
use crate::lang::{lang_for_path, LangDef};

/// これより大きいファイルは解析しない（索引の対象と同じ上限）
pub const MAX_RESOLVE_BYTES: usize = 1024 * 1024;

/// 言語ごとの解決規則。クエリで拾えない細かい規則をここに書く。
struct Spec {
    /// 対象の言語ID（`LangDef::id`）
    langs: &'static [&'static str],
    query: &'static str,
    /// 束縛（定義される名前）になるノードの種類
    binding_kinds: &'static [&'static str],
    /// ローカル変数の参照になりうるノードの種類
    ref_kinds: &'static [&'static str],
    /// パターンをたどるときに入らない (親の種類, フィールド名)。親の種類 `*` はすべてに一致
    skip_fields: &'static [(&'static str, &'static str)],
    /// パターンをたどるときに入らないノードの種類（型注釈、修飾パスなど）
    skip_kinds: &'static [&'static str],
    /// 大文字で始まる名前を束縛とみなさない（Rustの `None` や列挙子のパターン）
    skip_capitalized: bool,
    /// メンバー参照の (親の種類, メンバー側のフィールド, 修飾側のフィールド, パス形式か)
    members: &'static [(&'static str, &'static str, &'static str, bool)],
    /// ローカル変数の参照ではない位置 (親の種類, フィールド名)
    not_ref: &'static [(&'static str, &'static str)],
    /// `not_ref` を調べる前に読み飛ばす親の種類
    transparent: &'static [&'static str],
    /// この宣言の中の束縛は、宣言の終わりから見える（`let x = x + 1` の右辺は外側の `x`）
    after_end: &'static [&'static str],
    /// 中の定義が位置に関係なく見えるスコープ（ファイル直下は常にこの扱い）
    unordered_scopes: &'static [&'static str],
    /// 後で定義される名前も参照できる言語（関数内のどこで代入しても同じ変数になる）
    late_binding: bool,
    /// 外側のスコープが見えなくなるスコープ（Rubyのメソッドやクラス）
    barrier_scopes: &'static [&'static str],
    /// 内側の関数からは見えないスコープ（Pythonのクラス本体）
    class_scopes: &'static [&'static str],
    /// import元の区切り
    import_sep: &'static str,
    /// 名前のないimportの束縛名
    default_binding: DefaultBinding,
    /// 相対import（`.` 始まり）の解釈
    relative: Relative,
    /// import元の先頭から取り除く要素
    strip_heads: &'static [&'static str],
    /// 先頭が `strip_heads` でなければ、別パッケージの名前として取り除く（Rustのcrate名はディレクトリ名と一致しない）
    drop_package_head: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum DefaultBinding {
    None,
    /// `import a.b` は `a.b` で参照する（Python）
    SourceText,
    /// import pathの最後の要素がパッケージ名（Go）
    LastSegment,
}

#[derive(Clone, Copy, PartialEq)]
enum Relative {
    None,
    /// `./x`・`../x` をファイルパスとして解釈する
    Path,
    /// `.x`・`..x` をパッケージの階層として解釈する（Python）
    Dots,
}

const SPECS: &[Spec] = &[
    Spec {
        langs: &["rust"],
        query: include_str!("../queries/rust.scm"),
        binding_kinds: &["identifier", "shorthand_field_identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[("*", "type"), ("match_pattern", "condition")],
        skip_kinds: &["scoped_identifier", "scoped_type_identifier", "generic_type", "macro_invocation"],
        skip_capitalized: true,
        members: &[
            ("scoped_identifier", "name", "path", true),
            ("scoped_type_identifier", "name", "path", true),
            ("field_expression", "field", "value", false),
        ],
        not_ref: &[("scoped_identifier", "path"), ("macro_invocation", "macro"), ("use_list", ""), ("use_as_clause", ""), ("use_declaration", "")],
        transparent: &[],
        after_end: &["let_declaration", "let_condition"],
        unordered_scopes: &[],
        late_binding: false,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: "::",
        default_binding: DefaultBinding::None,
        relative: Relative::None,
        strip_heads: &["crate", "self", "super"],
        drop_package_head: true,
    },
    Spec {
        langs: &["javascript", "typescript", "tsx"],
        query: include_str!("../queries/javascript.scm"),
        binding_kinds: &["identifier", "shorthand_property_identifier_pattern"],
        ref_kinds: &["identifier", "shorthand_property_identifier"],
        skip_fields: &[
            ("*", "right"),
            ("*", "type"),
            ("*", "decorator"),
            ("pair_pattern", "key"),
            ("required_parameter", "value"),
            ("optional_parameter", "value"),
        ],
        skip_kinds: &["type_annotation", "computed_property_name"],
        skip_capitalized: false,
        members: &[("member_expression", "property", "object", false)],
        not_ref: &[("import_specifier", ""), ("namespace_import", ""), ("import_clause", "")],
        transparent: &[],
        after_end: &["variable_declarator"],
        unordered_scopes: &[],
        late_binding: true,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: "/",
        default_binding: DefaultBinding::None,
        relative: Relative::Path,
        strip_heads: &["@", "~", "#"],
        drop_package_head: false,
    },
    Spec {
        langs: &["python"],
        query: include_str!("../queries/python.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[("*", "type"), ("*", "value")],
        skip_kinds: &["attribute", "subscript"],
        skip_capitalized: false,
        members: &[("attribute", "attribute", "object", false)],
        not_ref: &[("keyword_argument", "name"), ("dotted_name", ""), ("aliased_import", "")],
        transparent: &[],
        after_end: &["assignment"],
        unordered_scopes: &[],
        late_binding: true,
        barrier_scopes: &[],
        class_scopes: &["class_definition"],
        import_sep: ".",
        default_binding: DefaultBinding::SourceText,
        relative: Relative::Dots,
        strip_heads: &[],
        drop_package_head: false,
    },
    Spec {
        langs: &["go"],
        query: include_str!("../queries/go.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[],
        skip_kinds: &[],
        skip_capitalized: false,
        members: &[
            ("selector_expression", "field", "operand", false),
            ("qualified_type", "name", "package", false),
        ],
        not_ref: &[("keyed_element", "key")],
        transparent: &["literal_element"],
        after_end: &["short_var_declaration", "var_spec", "const_spec"],
        unordered_scopes: &[],
        late_binding: false,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: "/",
        default_binding: DefaultBinding::LastSegment,
        relative: Relative::None,
        strip_heads: &[],
        drop_package_head: false,
    },
    Spec {
        langs: &["java"],
        query: include_str!("../queries/java.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[],
        skip_kinds: &[],
        skip_capitalized: false,
        members: &[
            ("method_invocation", "name", "object", false),
            ("field_access", "field", "object", false),
            ("scoped_identifier", "name", "scope", true),
            ("scoped_type_identifier", "name", "", true),
        ],
        not_ref: &[("import_declaration", ""), ("package_declaration", "")],
        transparent: &[],
        after_end: &["variable_declarator"],
        unordered_scopes: &["class_body"],
        late_binding: false,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: ".",
        default_binding: DefaultBinding::None,
        relative: Relative::None,
        strip_heads: &[],
        drop_package_head: false,
    },
    Spec {
        langs: &["c"],
        query: include_str!("../queries/c.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[("*", "value"), ("*", "size"), ("*", "type")],
        skip_kinds: &["function_declarator", "parameter_list"],
        skip_capitalized: false,
        members: &[("field_expression", "field", "argument", false)],
        not_ref: &[],
        transparent: &[],
        after_end: &["init_declarator"],
        unordered_scopes: &[],
        late_binding: false,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: "/",
        default_binding: DefaultBinding::None,
        relative: Relative::None,
        strip_heads: &[".", ".."],
        drop_package_head: false,
    },
    Spec {
        langs: &["cpp"],
        query: include_str!("../queries/cpp.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[("*", "value"), ("*", "size"), ("*", "type"), ("*", "default_value")],
        skip_kinds: &["function_declarator", "parameter_list", "qualified_identifier", "template_function"],
        skip_capitalized: false,
        members: &[
            ("field_expression", "field", "argument", false),
            ("qualified_identifier", "name", "scope", true),
        ],
        not_ref: &[],
        transparent: &[],
        after_end: &["init_declarator"],
        unordered_scopes: &[],
        late_binding: false,
        barrier_scopes: &[],
        class_scopes: &[],
        import_sep: "/",
        default_binding: DefaultBinding::None,
        relative: Relative::None,
        strip_heads: &[".", ".."],
        drop_package_head: false,
    },
    Spec {
        langs: &["ruby"],
        query: include_str!("../queries/ruby.scm"),
        binding_kinds: &["identifier"],
        ref_kinds: &["identifier"],
        skip_fields: &[("*", "value"), ("*", "right")],
        skip_kinds: &["call", "element_reference", "scope_resolution"],
        skip_capitalized: false,
        members: &[
            ("call", "method", "receiver", false),
            ("scope_resolution", "name", "scope", true),
        ],
        not_ref: &[],
        transparent: &[],
        after_end: &["assignment", "operator_assignment"],
        unordered_scopes: &[],
        late_binding: false,
        barrier_scopes: &["method", "singleton_method", "class", "module", "singleton_class"],
        class_scopes: &[],
        import_sep: "/",
        default_binding: DefaultBinding::None,
        relative: Relative::None,
        strip_heads: &[],
        drop_package_head: false,
    },
];

/// 言語ごとに組み立てたクエリ。JavaScriptとTypeScriptは規則を共有するが、
/// ノードの種類の番号が文法ごとに違うので、クエリは言語ごとに組み立てる。
static QUERIES: LazyLock<Vec<OnceLock<Option<Query>>>> =
    LazyLock::new(|| crate::lang::LANGS.iter().map(|_| OnceLock::new()).collect());

fn spec_for(lang: &LangDef) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.langs.contains(&lang.id))
}

fn query_for(lang: &LangDef) -> Option<(&'static Spec, &'static Query)> {
    let spec = spec_for(lang)?;
    let i = crate::lang::LANGS.iter().position(|l| std::ptr::eq(l, lang))?;
    let q = QUERIES[i]
        .get_or_init(|| match Query::new(&lang.language(), spec.query) {
            Ok(q) => Some(q),
            Err(e) => {
                eprintln!("resolve query error ({}): {e:?}", lang.id);
                None
            }
        })
        .as_ref()?;
    Some((spec, q))
}

/// 解決クエリを持つ全言語でクエリを組み立てる（テスト用）
pub fn check_queries() -> Vec<String> {
    let mut errors = Vec::new();
    for lang in crate::lang::LANGS {
        if let Some(spec) = spec_for(lang) {
            if let Err(e) = Query::new(&lang.language(), spec.query) {
                errors.push(format!("{}: {e:?}", lang.id));
            }
        }
    }
    errors
}

/// import元を、パスの要素の並びにしたもの
#[derive(Debug, Clone, PartialEq)]
pub struct ModPath {
    pub segs: Vec<String>,
    /// 相対importなどで、ルートからのパスが確定している
    pub exact: bool,
    /// 別パッケージの名前を外して照合している（当たっても確実ではない）
    pub guess: bool,
}

impl ModPath {
    /// 候補のファイルがこのimport元に当たるか
    pub fn matches(&self, path: &str) -> bool {
        if self.segs.is_empty() {
            return false;
        }
        let mut with_stem: Vec<&str> = path.split('/').collect();
        let file = with_stem.pop().unwrap_or("");
        let dir = with_stem.clone();
        let stem = file.split_once('.').map(|(s, _)| s).unwrap_or(file);
        with_stem.push(stem);
        let segs: Vec<&str> = self.segs.iter().map(String::as_str).collect();
        [dir, with_stem].iter().any(|form| {
            if form.is_empty() {
                return false;
            }
            if self.exact {
                return form.as_slice() == segs.as_slice();
            }
            // 末尾から一致する要素の数。Goのモジュールのように、import元の先頭や
            // フォルダの途中（`go/` など）が食い違っても、末尾2要素以上が一致すれば当たりとする
            let k = form.iter().rev().zip(segs.iter().rev()).take_while(|(a, b)| a == b).count();
            k == segs.len() || k == form.len() || k >= 2
        })
    }
}

/// クリック位置の解析結果
#[derive(Debug, Default)]
pub struct Analysis {
    /// ファイル内で確定した定義
    pub local: Option<Def>,
    /// クリックした位置そのものがローカルの定義
    pub at_local_definition: bool,
    /// 索引で探す名前（`import {a as b}` の `b` なら `a`）
    pub search: Option<String>,
    /// この名前のimport元
    pub hint: Option<ModPath>,
    /// このファイルがimportしているもの
    pub file_imports: Vec<ModPath>,
}

#[derive(Debug)]
struct Import {
    source: String,
    relative: bool,
    name: Option<String>,
    alias: Option<String>,
    /// `const {a} = require(...)` の左辺など、パターンで束縛される名前
    pattern_names: Vec<String>,
}

struct LocalDef<'t> {
    node: Node<'t>,
    outer: bool,
}

/// `src` の `line` 行目、UTF-16で `col` 列目にある `word` を解析する。
/// 位置の内容が `word` と一致しない（表示が古いなど）ときは `None`。
pub fn analyze(from: &str, src: &str, line: u32, col: u32, word: &str) -> Option<Analysis> {
    if src.len() > MAX_RESOLVE_BYTES || word.is_empty() {
        return None;
    }
    let lang = lang_for_path(Path::new(from))?;
    let (spec, query) = query_for(lang)?;
    let start = byte_offset(src, line, col)?;
    let end = start + word.len();
    if src.get(start..end) != Some(word) {
        return None;
    }

    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;
    let tree = parser.parse(src, None)?;
    let root = tree.root_node();
    let node = root.named_descendant_for_byte_range(start, end)?;
    if node.start_byte() != start || node.end_byte() != end {
        // 文字列やコメントの中など
        return Some(Analysis::default());
    }

    let bytes = src.as_bytes();
    let mut scopes: HashSet<usize> = HashSet::new();
    let mut defs: Vec<LocalDef> = Vec::new();
    let mut imports: Vec<Import> = Vec::new();
    let mut import_ranges: Vec<std::ops::Range<usize>> = Vec::new();

    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut it = cursor.matches(query, root, bytes);
    while let Some(m) = it.next() {
        let mut imp = Import {
            source: String::new(),
            relative: false,
            name: None,
            alias: None,
            pattern_names: Vec::new(),
        };
        let mut is_import = false;
        for c in m.captures() {
            let text = || c.node.utf8_text(bytes).unwrap_or("").to_string();
            match names[c.index as usize] {
                "scope" => {
                    scopes.insert(c.node.id());
                }
                "def" => defs.push(LocalDef { node: c.node, outer: false }),
                "def.outer" => defs.push(LocalDef { node: c.node, outer: true }),
                "def.pattern" => {
                    for n in bindings(spec, c.node, bytes) {
                        defs.push(LocalDef { node: n, outer: false });
                    }
                }
                "import.source" => {
                    is_import = true;
                    imp.source = text();
                }
                "import.relsource" => {
                    is_import = true;
                    imp.source = text();
                    imp.relative = true;
                }
                "import.name" => imp.name = Some(text()),
                "import.alias" => imp.alias = Some(text()),
                "import.pattern" => {
                    import_ranges.push(c.node.byte_range());
                    imp.pattern_names = bindings(spec, c.node, bytes)
                        .into_iter()
                        .filter_map(|n| n.utf8_text(bytes).ok().map(str::to_string))
                        .collect();
                }
                _ => {}
            }
        }
        if is_import {
            imports.push(imp);
        }
    }
    // importの左辺はローカル定義ではなくimportとして扱う
    defs.retain(|d| !import_ranges.iter().any(|r| r.contains(&d.node.start_byte())));

    let from_dir: Vec<&str> = match from.rsplit_once('/') {
        Some((d, _)) => d.split('/').collect(),
        None => Vec::new(),
    };
    let mut out = Analysis::default();
    let mut seen = HashSet::new();
    for imp in &imports {
        let p = mod_path(spec, &imp.source, imp.relative, &from_dir);
        if seen.insert(p.segs.clone()) {
            out.file_imports.push(p);
        }
    }

    let kind = node.kind();
    let anc = ancestors(root, node);
    let member = member_of(spec, node, &anc);
    let is_ref = member.is_none()
        && (spec.ref_kinds.contains(&kind) || spec.binding_kinds.contains(&kind))
        && !in_not_ref(spec, node, &anc);

    if is_ref {
        match defs.iter().find(|d| d.node.id() == node.id()) {
            // 関数名・クラス名そのものなら、同名のほかの定義（オーバーライドなど）を索引で探す
            Some(d) if d.outer => {}
            Some(_) => {
                out.at_local_definition = true;
                return Some(out);
            }
            None => {
                if let Some(def) = resolve_local(spec, root, node, &defs, &scopes, bytes) {
                    out.local = Some(to_def(from, src, def, word));
                    return Some(out);
                }
            }
        }
    }

    // `pkg.Func` や `mod::func` のように修飾されている
    if let Some(Some((qual, path_like))) = member {
        // 修飾側がローカル変数なら、同名のimportとは関係がない
        if spec.ref_kinds.contains(&qual.kind()) && resolve_local(spec, root, qual, &defs, &scopes, bytes).is_some() {
            return Some(out);
        }
        let qual_text = qual.utf8_text(bytes).unwrap_or("");
        let qual_segs = split_segs(qual_text);
        for imp in &imports {
            for b in binding_names(spec, imp) {
                let bsegs = split_segs(&b);
                if !bsegs.is_empty() && qual_segs.starts_with(&bsegs) {
                    let mut p = mod_path(spec, &imp.source, imp.relative, &from_dir);
                    // `from pkg import mod` の `mod.f()` は、名前までがモジュールのパス。
                    // JSの `import {Foo} from './x'` の `Foo.bar()` は `./x` までがパス。
                    if let Some(name) = &imp.name {
                        if !p.exact || spec.relative == Relative::Dots {
                            p.segs.push(name.clone());
                        }
                    }
                    p.segs.extend(qual_segs[bsegs.len()..].iter().cloned());
                    out.hint = Some(p);
                    return Some(out);
                }
            }
        }
        if path_like {
            let p = mod_path(spec, qual_text, false, &from_dir);
            if !p.segs.is_empty() {
                out.hint = Some(p);
            }
        }
        return Some(out);
    }
    if member.is_some() {
        return Some(out);
    }

    // importした名前そのもの
    for imp in &imports {
        let is_alias = imp.alias.as_deref() == Some(word);
        // `import {a as b}` の `a`（import文の中の元の名前）も含める
        let direct = is_alias || imp.name.as_deref() == Some(word) || imp.pattern_names.iter().any(|n| n == word);
        if direct {
            if is_alias {
                out.search = imp.name.clone();
            }
            out.hint = Some(mod_path(spec, &imp.source, imp.relative, &from_dir));
            return Some(out);
        }
    }
    Some(out)
}

/// importが作る束縛名（`as` の別名、名前、パッケージ名など）
fn binding_names(spec: &Spec, imp: &Import) -> Vec<String> {
    if let Some(a) = &imp.alias {
        return vec![a.clone()];
    }
    if let Some(n) = &imp.name {
        return vec![n.clone()];
    }
    match spec.default_binding {
        DefaultBinding::None => Vec::new(),
        DefaultBinding::SourceText => vec![imp.source.clone()],
        DefaultBinding::LastSegment => {
            let src = imp.source.trim_matches(|c| c == '"' || c == '`');
            let segs: Vec<&str> = src.split('/').collect();
            // `example.com/x/v2` のようなメジャーバージョンの要素は飛ばす
            let last = segs
                .iter()
                .rev()
                .find(|s| !(s.len() >= 2 && s.starts_with('v') && s[1..].chars().all(|c| c.is_ascii_digit())))
                .copied()
                .unwrap_or("");
            vec![last.to_string()]
        }
    }
}

fn split_segs(s: &str) -> Vec<String> {
    s.split("::")
        .flat_map(|p| p.split('.'))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// import元の文字列を、ルートからのパス要素の並びにする
fn mod_path(spec: &Spec, source: &str, relsource: bool, from_dir: &[&str]) -> ModPath {
    let src = source.trim_matches(|c| c == '"' || c == '\'' || c == '`' || c == '<' || c == '>');
    let strip_ext = |segs: &mut Vec<String>| {
        if spec.import_sep == "/" {
            if let Some(last) = segs.last_mut() {
                if let Some((stem, _)) = last.rsplit_once('.') {
                    if !stem.is_empty() {
                        *last = stem.to_string();
                    }
                }
            }
        }
    };
    let relative_path = relsource || (spec.relative == Relative::Path && src.starts_with('.'));
    if relative_path {
        let mut segs: Vec<String> = from_dir.iter().map(|s| s.to_string()).collect();
        for part in src.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    segs.pop();
                }
                p => segs.push(p.to_string()),
            }
        }
        strip_ext(&mut segs);
        return ModPath { segs, exact: true, guess: false };
    }
    if spec.relative == Relative::Dots && src.starts_with('.') {
        let dots = src.chars().take_while(|&c| c == '.').count();
        let mut segs: Vec<String> = from_dir.iter().map(|s| s.to_string()).collect();
        for _ in 1..dots {
            segs.pop();
        }
        segs.extend(src[dots..].split('.').filter(|s| !s.is_empty()).map(str::to_string));
        return ModPath { segs, exact: true, guess: false };
    }
    let mut segs: Vec<String> = src
        .split(spec.import_sep)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let mut guess = false;
    if !segs.first().is_some_and(|s| spec.strip_heads.contains(&s.as_str())) && spec.drop_package_head && segs.len() >= 2 {
        segs.remove(0);
        guess = true;
    }
    while segs.first().is_some_and(|s| spec.strip_heads.contains(&s.as_str())) {
        segs.remove(0);
    }
    strip_ext(&mut segs);
    ModPath { segs, exact: false, guess }
}

/// パターンの中から束縛される名前のノードを集める
fn bindings<'t>(spec: &Spec, node: Node<'t>, bytes: &[u8]) -> Vec<Node<'t>> {
    // 深く入れ子になったパターンでスタックがあふれないよう、再帰せずに明示的なスタックでたどる
    let mut out = Vec::new();
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        if spec.binding_kinds.contains(&node.kind()) {
            let capitalized = bytes.get(node.start_byte()).is_some_and(|b| b.is_ascii_uppercase());
            if !(spec.skip_capitalized && capitalized) {
                out.push(node);
            }
            continue;
        }
        if spec.skip_kinds.contains(&node.kind()) {
            continue;
        }
        let mut children = Vec::new();
        let mut cursor = node.walk();
        if cursor.goto_first_child() {
            loop {
                let child = cursor.node();
                let field = cursor.field_name().unwrap_or("");
                let skipped = spec
                    .skip_fields
                    .iter()
                    .any(|&(p, f)| f == field && (p == "*" || p == node.kind()));
                if child.is_named() && !skipped {
                    children.push(child);
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
        // ソース上の順に取り出せるよう、逆順に積む
        stack.extend(children.into_iter().rev());
    }
    out
}

/// `node` の祖先を、親から順にルートまで並べる。
/// `Node::parent` は呼ぶたびにルートからたどり直すので、深い入れ子で何度も呼ぶと
/// 深さの2乗の時間がかかる。ここでルートから一度だけたどる。
fn ancestors<'t>(root: Node<'t>, node: Node<'t>) -> Vec<Node<'t>> {
    let mut path = Vec::new();
    let mut cur = root;
    while cur.id() != node.id() {
        path.push(cur);
        match cur.child_with_descendant(node) {
            Some(c) if c.id() != cur.id() => cur = c,
            _ => break,
        }
    }
    path.reverse();
    path
}

/// ノードが親の中でどのフィールドにあるか
fn field_in<'t>(parent: Node<'t>, node: Node<'t>) -> Option<&'t str> {
    // Node::field_name_for_child は名前のない子の数え方がずれることがあるので、カーソルで探す
    let mut cursor = parent.walk();
    if !cursor.goto_first_child() {
        return None;
    }
    loop {
        if cursor.node().id() == node.id() {
            return cursor.field_name();
        }
        if !cursor.goto_next_sibling() {
            return None;
        }
    }
}

/// メンバー参照のメンバー側（`a.b` の `b`）なら `Some`。中身は修飾側のノードとパス形式か。
/// 修飾のないメソッド呼び出し（Javaの `foo()`）のように修飾側がなければ `Some(None)`。
/// `anc` は `node` の祖先（親から順）。
fn member_of<'t>(spec: &Spec, node: Node<'t>, anc: &[Node<'t>]) -> Option<Option<(Node<'t>, bool)>> {
    let parent = *anc.first()?;
    let field = field_in(parent, node)?;
    spec.members
        .iter()
        .find(|&&(kind, member, _, _)| parent.kind() == kind && field == member)
        .map(|&(_, _, object, path_like)| parent.child_by_field_name(object).map(|q| (q, path_like)))
}

fn in_not_ref(spec: &Spec, node: Node, anc: &[Node]) -> bool {
    let mut cur = node;
    let mut i = 0;
    while i < anc.len() && spec.transparent.contains(&anc[i].kind()) {
        cur = anc[i];
        i += 1;
    }
    let Some(&parent) = anc.get(i) else {
        return false;
    };
    let field = field_in(parent, cur).unwrap_or("");
    spec.not_ref.iter().any(|&(kind, f)| {
        if f.is_empty() {
            // 親の種類だけで判定する（祖先にあれば該当）
            anc[i..].iter().any(|n| n.kind() == kind)
        } else {
            parent.kind() == kind && field == f
        }
    })
}

fn is_scope(scopes: &HashSet<usize>, root: Node, n: Node) -> bool {
    n.id() == root.id() || scopes.contains(&n.id())
}

/// 定義が属するスコープ。`anc` は定義のノードの祖先（親から順）。
fn scope_of<'t>(scopes: &HashSet<usize>, root: Node<'t>, def: &LocalDef<'t>, anc: &[Node<'t>]) -> Node<'t> {
    for (i, &n) in anc.iter().enumerate() {
        // 関数名などは、その関数自身ではなく外側のスコープに属する
        if is_scope(scopes, root, n) && !(i == 0 && def.outer) {
            return n;
        }
    }
    root
}

/// 定義が見え始める位置。`anc` は定義のノードの祖先（親から順）。
fn visible_from(spec: &Spec, scope: Node, def: Node, anc: &[Node]) -> usize {
    let mut from = def.start_byte();
    for n in anc {
        if n.id() == scope.id() {
            break;
        }
        if spec.after_end.contains(&n.kind()) {
            from = n.end_byte();
        }
    }
    from
}

fn resolve_local<'t>(
    spec: &Spec,
    root: Node<'t>,
    node: Node<'t>,
    defs: &[LocalDef<'t>],
    scopes: &HashSet<usize>,
    bytes: &[u8],
) -> Option<Node<'t>> {
    let name = node.utf8_text(bytes).ok()?;
    let pos = node.start_byte();
    // 参照から見えるスコープを内側から順に並べる
    let mut chain: Vec<Node> = Vec::new();
    let mut passed_function = false;
    for n in ancestors(root, node) {
        if is_scope(scopes, root, n) {
            let is_class = spec.class_scopes.contains(&n.kind());
            if !(is_class && passed_function) {
                chain.push(n);
            }
            if !is_class {
                passed_function = true;
            }
            if spec.barrier_scopes.contains(&n.kind()) {
                break;
            }
        }
    }
    if chain.last().map(|n| n.id()) != Some(root.id()) && !chain.iter().any(|n| spec.barrier_scopes.contains(&n.kind())) {
        chain.push(root);
    }

    let mut by_scope: HashMap<usize, Vec<(usize, Node)>> = HashMap::new();
    for d in defs {
        if d.node.utf8_text(bytes).ok() != Some(name) {
            continue;
        }
        let anc = ancestors(root, d.node);
        let scope = scope_of(scopes, root, d, &anc);
        let from = visible_from(spec, scope, d.node, &anc);
        by_scope.entry(scope.id()).or_default().push((from, d.node));
    }

    for scope in &chain {
        let Some(list) = by_scope.get(&scope.id()) else {
            continue;
        };
        // 参照より前の、いちばん近い定義
        if let Some((_, n)) = list.iter().filter(|(f, _)| *f <= pos).max_by_key(|(f, _)| *f) {
            return Some(*n);
        }
        let unordered = scope.id() == root.id() || spec.unordered_scopes.contains(&scope.kind());
        if unordered || spec.late_binding {
            if let Some((_, n)) = list.iter().min_by_key(|(f, _)| *f) {
                return Some(*n);
            }
        }
    }
    None
}

fn to_def(from: &str, src: &str, node: Node, word: &str) -> Def {
    let row = node.start_position().row;
    let line_start = node.start_byte() - node.start_position().column;
    let line_text = src[line_start..].lines().next().unwrap_or("");
    let col: usize = src[line_start..node.start_byte()].encode_utf16().count();
    Def {
        name: word.to_string(),
        path: from.to_string(),
        line: row as u32,
        col: col as u32,
        kind: "local".to_string(),
        text: line_text.trim().chars().take(200).collect(),
    }
}

/// 行番号とUTF-16の列から、バイト位置を求める
fn byte_offset(src: &str, line: u32, col: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 0..line {
        start += src[start..].find('\n')? + 1;
    }
    let line_text = src[start..].split('\n').next().unwrap_or("");
    let mut units = 0u32;
    for (i, ch) in line_text.char_indices() {
        if units == col {
            return Some(start + i);
        }
        units += ch.len_utf16() as u32;
    }
    (units == col).then_some(start + line_text.len())
}

/// 定義ジャンプの結果
#[derive(Debug, Default, serde::Serialize)]
pub struct DefLookup {
    /// 索引ができていて検索できた（ローカルで確定した場合も `true`）
    pub ready: bool,
    pub items: Vec<Def>,
    /// 候補が絞り込めたので、一覧を出さずに先頭へ移動してよい
    pub jump: bool,
    /// クリックした位置そのものが定義で、ほかに候補がない
    pub at_definition: bool,
}

/// クリックした位置（`pos` は行とUTF-16の列）の `name` の定義を探す。
/// `src` はクリックしたファイルの内容（読めなければ `None`）。
pub fn lookup(index: Option<&Index>, from: &str, src: Option<&str>, name: &str, pos: Option<(u32, u32)>) -> DefLookup {
    let analysis = match (src, pos) {
        (Some(src), Some((line, col))) => analyze(from, src, line, col, name),
        _ => None,
    }
    .unwrap_or_default();

    if analysis.at_local_definition {
        return DefLookup {
            ready: true,
            at_definition: true,
            ..Default::default()
        };
    }
    if let Some(def) = analysis.local {
        return DefLookup {
            ready: true,
            items: vec![def],
            jump: true,
            at_definition: false,
        };
    }
    let Some(index) = index else {
        return DefLookup::default();
    };
    let search = analysis.search.as_deref().unwrap_or(name);
    let mut ranked = index.find_ranked(search, from, analysis.hint.as_ref(), &analysis.file_imports);
    let before = ranked.len();
    if let Some((line, col)) = pos {
        ranked.retain(|(_, d)| !(d.path == from && d.line == line && d.col == col));
    }
    if ranked.is_empty() {
        return DefLookup {
            ready: true,
            at_definition: before > 0,
            ..Default::default()
        };
    }
    let hinted = ranked.iter().filter(|(t, _)| *t == Tier::Hint).count();
    let same_file = ranked.iter().filter(|(t, _)| *t == Tier::SameFile).count();
    let sure_hint = analysis.hint.as_ref().is_some_and(|h| !h.guess);
    let jump = ranked.len() == 1 || (sure_hint && hinted == 1) || (hinted == 0 && same_file == 1);
    DefLookup {
        ready: true,
        items: ranked.into_iter().map(|(_, d)| d).collect(),
        jump,
        at_definition: false,
    }
}

/// 候補の順位の区分（小さいほど上位）
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// この名前のimport元に当たる
    Hint,
    SameFile,
    /// このファイルがimportしているファイル
    Imported,
    SameLang,
    OtherLang,
}
