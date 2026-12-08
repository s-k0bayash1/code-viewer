//! ソースコードを行ごとのハイライト済みHTMLに変換する。

use std::sync::LazyLock;

use tree_sitter_highlight::{Highlighter, HtmlRenderer};

use crate::lang::{lang_by_name, LangDef, HIGHLIGHT_NAMES};

/// これより大きいファイルは構文解析せずプレーンテキストで表示する
pub const MAX_HIGHLIGHT_BYTES: usize = 2 * 1024 * 1024;

/// キャプチャ名 `function.method` を `class="t-function t-method"` に変換したもの
static CLASS_ATTRS: LazyLock<Vec<String>> = LazyLock::new(|| {
    HIGHLIGHT_NAMES
        .iter()
        .map(|n| {
            let classes: Vec<String> = n.split('.').map(|p| format!("t-{p}")).collect();
            format!("class=\"{}\"", classes.join(" "))
        })
        .collect()
});

pub fn escape_html(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
}

fn plain_lines(src: &str) -> Vec<String> {
    src.split('\n')
        .map(|l| {
            let mut s = String::with_capacity(l.len());
            escape_html(l.strip_suffix('\r').unwrap_or(l), &mut s);
            s
        })
        .collect()
}

/// 行ごとのHTML（各行は閉じたspanだけを含む）を返す。
/// 言語が不明、大きすぎる、または解析に失敗したときはエスケープしたテキストを返す。
pub fn highlight_lines(lang: Option<&LangDef>, src: &str) -> Vec<String> {
    let config = match lang.and_then(|l| l.highlight_config()) {
        Some(c) if src.len() <= MAX_HIGHLIGHT_BYTES => c,
        _ => return plain_lines(src),
    };
    let normalized;
    let src = if src.contains('\r') {
        normalized = src.replace("\r\n", "\n");
        normalized.as_str()
    } else {
        src
    };

    let mut highlighter = Highlighter::new();
    let events = match highlighter.highlight(config, src.as_bytes(), None, None, |name| {
        lang_by_name(name).and_then(|l| l.highlight_config())
    }) {
        Ok(e) => e,
        Err(_) => return plain_lines(src),
    };
    let mut renderer = HtmlRenderer::new();
    let attrs = &*CLASS_ATTRS;
    if renderer
        .render(events, src.as_bytes(), &|h, out| {
            out.extend_from_slice(attrs[h.0].as_bytes())
        })
        .is_err()
    {
        return plain_lines(src);
    }
    let mut lines: Vec<String> = renderer
        .lines()
        .map(|l| l.strip_suffix('\n').unwrap_or(l).to_string())
        .collect();
    // 末尾が改行で終わるファイルは、プレーン表示と同じく最後に空行を持たせる
    if src.ends_with('\n') {
        lines.push(String::new());
    }
    lines
}

/// Markdownのコードブロック用。全体を1つのHTML文字列で返す。
pub fn highlight_block(lang_name: &str, src: &str) -> String {
    highlight_lines(lang_by_name(lang_name), src).join("\n")
}
