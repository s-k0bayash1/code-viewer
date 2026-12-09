//! 対応言語の登録表。言語を追加するときはここだけを編集する。

use std::path::Path;
use std::sync::{LazyLock, OnceLock};

use tree_sitter::Language;
use tree_sitter_highlight::HighlightConfiguration;
use tree_sitter_tags::TagsConfiguration;

/// ハイライトで認識するキャプチャ名。CSSでは `.t-<名前の各要素>` で装飾する。
pub const HIGHLIGHT_NAMES: &[&str] = &[
    "attribute",
    "boolean",
    "character",
    "comment",
    "constant",
    "constant.builtin",
    "constructor",
    "embedded",
    "escape",
    "function",
    "function.builtin",
    "function.macro",
    "function.method",
    "keyword",
    "label",
    "module",
    "number",
    "operator",
    "property",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.special",
    "string",
    "string.escape",
    "string.special",
    "tag",
    "type",
    "type.builtin",
    "variable",
    "variable.builtin",
    "variable.parameter",
];

pub struct LangDef {
    pub id: &'static str,
    pub exts: &'static [&'static str],
    pub file_names: &'static [&'static str],
    /// コードブロックの言語指定などで使う別名
    pub aliases: &'static [&'static str],
    language: fn() -> Language,
    highlights: &'static [&'static str],
    injections: &'static str,
    locals: &'static str,
    tags: &'static [&'static str],
}

pub static LANGS: &[LangDef] = &[
    LangDef {
        id: "rust",
        exts: &["rs"],
        file_names: &[],
        aliases: &["rs"],
        language: || tree_sitter_rust::LANGUAGE.into(),
        highlights: &[tree_sitter_rust::HIGHLIGHTS_QUERY],
        injections: tree_sitter_rust::INJECTIONS_QUERY,
        locals: "",
        tags: &[tree_sitter_rust::TAGS_QUERY],
    },
    LangDef {
        id: "javascript",
        exts: &["js", "mjs", "cjs", "jsx"],
        file_names: &[],
        aliases: &["js", "jsx", "node"],
        language: || tree_sitter_javascript::LANGUAGE.into(),
        highlights: &[
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
        ],
        injections: tree_sitter_javascript::INJECTIONS_QUERY,
        locals: tree_sitter_javascript::LOCALS_QUERY,
        tags: &[tree_sitter_javascript::TAGS_QUERY],
    },
    LangDef {
        id: "typescript",
        exts: &["ts", "mts", "cts"],
        file_names: &[],
        aliases: &["ts"],
        language: || tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        // TypeScriptのクエリはJavaScriptのクエリへの追加分なので両方を連結する
        highlights: &[
            tree_sitter_typescript::HIGHLIGHTS_QUERY,
            tree_sitter_javascript::HIGHLIGHT_QUERY,
        ],
        injections: tree_sitter_javascript::INJECTIONS_QUERY,
        locals: tree_sitter_typescript::LOCALS_QUERY,
        tags: &[
            tree_sitter_typescript::TAGS_QUERY,
            tree_sitter_javascript::TAGS_QUERY,
        ],
    },
    LangDef {
        id: "tsx",
        exts: &["tsx"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_typescript::LANGUAGE_TSX.into(),
        highlights: &[
            tree_sitter_typescript::HIGHLIGHTS_QUERY,
            tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
            tree_sitter_javascript::HIGHLIGHT_QUERY,
        ],
        injections: tree_sitter_javascript::INJECTIONS_QUERY,
        locals: tree_sitter_typescript::LOCALS_QUERY,
        tags: &[
            tree_sitter_typescript::TAGS_QUERY,
            tree_sitter_javascript::TAGS_QUERY,
        ],
    },
    LangDef {
        id: "python",
        exts: &["py", "pyi", "pyw"],
        file_names: &[],
        aliases: &["py", "python3"],
        language: || tree_sitter_python::LANGUAGE.into(),
        highlights: &[tree_sitter_python::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[tree_sitter_python::TAGS_QUERY],
    },
    LangDef {
        id: "go",
        exts: &["go"],
        file_names: &[],
        aliases: &["golang"],
        language: || tree_sitter_go::LANGUAGE.into(),
        highlights: &[tree_sitter_go::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[tree_sitter_go::TAGS_QUERY],
    },
    LangDef {
        id: "java",
        exts: &["java"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_java::LANGUAGE.into(),
        highlights: &[tree_sitter_java::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        // 付属のtagsクエリは record を拾わないので足す
        tags: &[tree_sitter_java::TAGS_QUERY, "(record_declaration name: (identifier) @name) @definition.class"],
    },
    LangDef {
        id: "c",
        exts: &["c", "h"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_c::LANGUAGE.into(),
        highlights: &[tree_sitter_c::HIGHLIGHT_QUERY],
        injections: "",
        locals: "",
        tags: &[tree_sitter_c::TAGS_QUERY],
    },
    LangDef {
        id: "cpp",
        exts: &["cc", "cpp", "cxx", "hpp", "hh", "hxx", "ipp"],
        file_names: &[],
        aliases: &["c++"],
        language: || tree_sitter_cpp::LANGUAGE.into(),
        // C++のクエリはCのクエリへの追加分
        highlights: &[tree_sitter_cpp::HIGHLIGHT_QUERY, tree_sitter_c::HIGHLIGHT_QUERY],
        injections: "",
        locals: "",
        tags: &[tree_sitter_cpp::TAGS_QUERY],
    },
    LangDef {
        id: "ruby",
        exts: &["rb", "rake", "gemspec"],
        file_names: &["Gemfile", "Rakefile"],
        aliases: &["rb"],
        language: || tree_sitter_ruby::LANGUAGE.into(),
        highlights: &[tree_sitter_ruby::HIGHLIGHTS_QUERY],
        injections: "",
        locals: tree_sitter_ruby::LOCALS_QUERY,
        tags: &[tree_sitter_ruby::TAGS_QUERY],
    },
    LangDef {
        id: "bash",
        exts: &["sh", "bash", "zsh"],
        file_names: &[".bashrc", ".zshrc", ".profile"],
        aliases: &["sh", "shell", "zsh", "console"],
        language: || tree_sitter_bash::LANGUAGE.into(),
        highlights: &[tree_sitter_bash::HIGHLIGHT_QUERY],
        injections: "",
        locals: "",
        tags: &[],
    },
    LangDef {
        id: "json",
        exts: &["json", "jsonc", "json5"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_json::LANGUAGE.into(),
        highlights: &[tree_sitter_json::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[],
    },
    LangDef {
        id: "yaml",
        exts: &["yaml", "yml"],
        file_names: &[],
        aliases: &["yml"],
        language: || tree_sitter_yaml::LANGUAGE.into(),
        highlights: &[tree_sitter_yaml::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[],
    },
    LangDef {
        id: "toml",
        exts: &["toml"],
        file_names: &["Cargo.lock"],
        aliases: &[],
        language: || tree_sitter_toml_ng::LANGUAGE.into(),
        highlights: &[tree_sitter_toml_ng::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[],
    },
    LangDef {
        id: "css",
        exts: &["css"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_css::LANGUAGE.into(),
        highlights: &[tree_sitter_css::HIGHLIGHTS_QUERY],
        injections: "",
        locals: "",
        tags: &[],
    },
    LangDef {
        id: "html",
        exts: &["html", "htm", "xhtml"],
        file_names: &[],
        aliases: &[],
        language: || tree_sitter_html::LANGUAGE.into(),
        highlights: &[tree_sitter_html::HIGHLIGHTS_QUERY],
        injections: tree_sitter_html::INJECTIONS_QUERY,
        locals: "",
        tags: &[],
    },
];

static HL_CONFIGS: LazyLock<Vec<OnceLock<Option<HighlightConfiguration>>>> =
    LazyLock::new(|| LANGS.iter().map(|_| OnceLock::new()).collect());
static TAG_CONFIGS: LazyLock<Vec<OnceLock<Option<TagsConfiguration>>>> =
    LazyLock::new(|| LANGS.iter().map(|_| OnceLock::new()).collect());

impl LangDef {
    fn index(&self) -> usize {
        LANGS.iter().position(|l| std::ptr::eq(l, self)).unwrap()
    }

    pub fn language(&self) -> Language {
        (self.language)()
    }

    pub fn has_tags(&self) -> bool {
        !self.tags.is_empty()
    }

    /// ハイライト設定を初回利用時に作る。クエリが壊れている言語は `None`。
    pub fn highlight_config(&self) -> Option<&'static HighlightConfiguration> {
        HL_CONFIGS[self.index()]
            .get_or_init(|| {
                let query = self.highlights.join("\n");
                match HighlightConfiguration::new(
                    (self.language)(),
                    self.id,
                    &query,
                    self.injections,
                    self.locals,
                ) {
                    Ok(mut c) => {
                        c.configure(HIGHLIGHT_NAMES);
                        Some(c)
                    }
                    Err(e) => {
                        eprintln!("highlight query error ({}): {e:?}", self.id);
                        None
                    }
                }
            })
            .as_ref()
    }

    pub fn tags_config(&self) -> Option<&'static TagsConfiguration> {
        if self.tags.is_empty() {
            return None;
        }
        TAG_CONFIGS[self.index()]
            .get_or_init(|| {
                let query = self.tags.join("\n");
                match TagsConfiguration::new((self.language)(), &query, "") {
                    Ok(c) => Some(c),
                    Err(e) => {
                        eprintln!("tags query error ({}): {e:?}", self.id);
                        None
                    }
                }
            })
            .as_ref()
    }
}

pub fn lang_for_path(path: &Path) -> Option<&'static LangDef> {
    let file_name = path.file_name()?.to_str()?;
    if let Some(l) = LANGS.iter().find(|l| l.file_names.contains(&file_name)) {
        return Some(l);
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    LANGS.iter().find(|l| l.exts.contains(&ext.as_str()))
}

/// コードブロックの言語指定や、injectionで指定される言語名から引く
pub fn lang_by_name(name: &str) -> Option<&'static LangDef> {
    let name = name.trim().to_ascii_lowercase();
    LANGS.iter().find(|l| {
        l.id == name || l.aliases.contains(&name.as_str()) || l.exts.contains(&name.as_str())
    })
}
