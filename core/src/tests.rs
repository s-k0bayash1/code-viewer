use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::*;

#[test]
fn all_queries_compile() {
    for l in LANGS {
        assert!(l.highlight_config().is_some(), "highlight query: {}", l.id);
        if l.has_tags() {
            assert!(l.tags_config().is_some(), "tags query: {}", l.id);
        }
    }
}

#[test]
fn highlights_rust() {
    let lines = highlight_lines(lang_for_path(Path::new("a.rs")), "fn main() {\n    let x = \"<a>\";\n}\n");
    assert_eq!(lines.len(), 4);
    assert!(lines[0].contains("t-keyword"), "{}", lines[0]);
    assert!(lines[1].contains("&lt;a&gt;"), "{}", lines[1]);
    assert_eq!(lines[3], "");
}

#[test]
fn highlights_html_with_injected_script() {
    let src = "<div>\n<script>\nconst a = 1;\n</script>\n</div>";
    let lines = highlight_lines(lang_for_path(Path::new("a.html")), src);
    assert!(lines[0].contains("t-tag"), "{}", lines[0]);
    assert!(lines[2].contains("t-keyword"), "{}", lines[2]);
}

#[test]
fn plain_text_is_escaped() {
    let lines = highlight_lines(None, "a<b\r\nc");
    assert_eq!(lines, vec!["a&lt;b", "c"]);
}

#[test]
fn markdown_renders_code_blocks() {
    let r = render_markdown("# T\n\n```rust\nfn f() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
    assert!(!r.has_mermaid);
    let html = r.html;
    assert!(html.contains("<h1>T</h1>"));
    assert!(html.contains("language-rust"));
    assert!(html.contains("t-keyword"));
    assert!(html.contains("<table>"));
}

#[test]
fn index_finds_definitions_across_languages() {
    let dir = std::env::temp_dir().join(format!("cv-core-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/sub")).unwrap();
    std::fs::create_dir_all(dir.join("ignored")).unwrap();
    std::fs::write(dir.join(".gitignore"), "ignored/\n").unwrap();
    std::fs::write(dir.join("src/main.rs"), "fn main() { helper(); }\nstruct Point { x: i32 }\n").unwrap();
    std::fs::write(dir.join("src/sub/util.rs"), "pub fn helper() {}\n").unwrap();
    std::fs::write(dir.join("src/app.ts"), "export class Point {}\ninterface Shape { area(): number }\nfunction helper() {}\n").unwrap();
    std::fs::write(dir.join("src/m.py"), "def helper():\n    pass\nclass Point:\n    pass\n").unwrap();
    std::fs::write(dir.join("src/m.go"), "package m\nfunc Helper() {}\ntype Point struct{}\n").unwrap();
    std::fs::write(dir.join("ignored/x.rs"), "fn helper() {}\n").unwrap();

    let idx = Index::build(&dir, &AtomicBool::new(false));
    assert!(idx.files.contains(&"src/main.rs".to_string()));
    assert!(!idx.files.iter().any(|f| f.starts_with("ignored/")), "{:?}", idx.files);

    // 同じ言語の定義が先に来る
    let defs = idx.find("helper", "src/main.rs");
    assert!(defs.len() >= 3, "{defs:?}");
    assert_eq!(defs[0].path, "src/sub/util.rs");
    assert_eq!(defs[0].line, 0);

    // 同じファイル内の定義が最優先
    let defs = idx.find("Point", "src/app.ts");
    assert_eq!(defs[0].path, "src/app.ts");

    assert_eq!(idx.find("Shape", "src/app.ts")[0].kind, "interface");
    assert_eq!(idx.find("Helper", "src/m.go")[0].path, "src/m.go");

    let syms = idx.search_symbols("poi", 10);
    assert!(syms.iter().all(|d| d.name == "Point"));
    assert_eq!(idx.search_files("utilrs", 5)[0], "src/sub/util.rs");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_keeps_mermaid_source() {
    let r = render_markdown("```mermaid\ngraph TD\n  A-->B[\"<b>x</b>\"]\n```\n");
    assert!(r.has_mermaid);
    assert!(r.html.contains("<pre class=\"mermaid\">graph TD\n  A--&gt;B[&quot;&lt;b&gt;x&lt;/b&gt;&quot;]</pre>"), "{}", r.html);
    assert!(!r.html.contains("t-"), "mermaidはハイライトしない: {}", r.html);
}
