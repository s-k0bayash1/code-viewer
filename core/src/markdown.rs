//! MarkdownをHTMLに変換する。コードブロックはtree-sitterでハイライトする。
//! 言語が `mermaid` のコードブロックは、画面側でmermaidが図にできる形で出力する。

use pulldown_cmark::{html, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::highlight::{escape_html, highlight_block};

pub struct Rendered {
    pub html: String,
    /// mermaidのコードブロックを含むか（含むときだけmermaidを読み込む）
    pub has_mermaid: bool,
}

pub fn render_markdown(src: &str) -> Rendered {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_GFM;

    let mut events = Vec::new();
    let mut code: Option<(String, String)> = None; // (言語, 本文)
    let mut has_mermaid = false;
    for ev in Parser::new_ext(src, opts) {
        match ev {
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split([' ', ',', '{']).next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((lang, String::new()));
            }
            Event::Text(t) if code.is_some() => {
                code.as_mut().unwrap().1.push_str(&t);
            }
            Event::End(TagEnd::CodeBlock) => {
                let (lang, body) = code.take().unwrap_or_default();
                let body = body.strip_suffix('\n').unwrap_or(&body);
                if lang.eq_ignore_ascii_case("mermaid") {
                    // mermaidは要素の文字列を図の定義として読むので、エスケープしたまま入れる
                    has_mermaid = true;
                    let mut out = String::from("<pre class=\"mermaid\">");
                    escape_html(body, &mut out);
                    out.push_str("</pre>\n");
                    events.push(Event::Html(out.into()));
                    continue;
                }
                let mut out = String::from("<pre><code");
                if !lang.is_empty() {
                    out.push_str(" class=\"language-");
                    escape_html(&lang, &mut out);
                    out.push('"');
                }
                out.push('>');
                out.push_str(&highlight_block(&lang, body));
                out.push_str("</code></pre>\n");
                events.push(Event::Html(out.into()));
            }
            other => events.push(other),
        }
    }
    let mut out = String::with_capacity(src.len() * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    Rendered {
        html: out,
        has_mermaid,
    }
}
