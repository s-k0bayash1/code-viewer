//! プレビュー用の `cvfile://localhost/<相対パス>` を処理する。
//! HTMLや画像はそのまま返し、Markdownは描画済みのHTML文書にして返す。
//! プレビューはsandbox付きiframeで表示し、アプリ本体（tauri://）とは別オリジンになる。

use std::path::Path;

use percent_encoding::percent_decode_str;
use tauri::http::{header, Request, Response, StatusCode};

use crate::Workspace;

const TOKENS_CSS: &str = include_str!("../../ui/tokens.css");
const MARKDOWN_CSS: &str = include_str!("../../ui/markdown.css");
const MARKDOWN_CSP: &str = "default-src 'none'; img-src cvfile: data: https: http:; \
     style-src 'unsafe-inline' cvfile:; media-src cvfile: https:";

fn mime(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "xhtml" => "application/xhtml+xml",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "txt" | "md" | "markdown" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn error(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(msg.as_bytes().to_vec())
        .unwrap()
}

fn markdown_document(title: &str, src: &str) -> Vec<u8> {
    let body = cv_core::render_markdown(src);
    let mut t = String::new();
    cv_core::highlight::escape_html(title, &mut t);
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <title>{t}</title><style>{TOKENS_CSS}\n{MARKDOWN_CSS}</style></head>\
         <body><article class=\"markdown-body\">{body}</article></body></html>"
    )
    .into_bytes()
}

pub fn respond(ws: Option<&Workspace>, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(ws) = ws else {
        return error(StatusCode::NOT_FOUND, "no workspace");
    };
    let raw = request.uri().path().trim_start_matches('/');
    let Ok(rel) = percent_decode_str(raw).decode_utf8() else {
        return error(StatusCode::BAD_REQUEST, "bad path");
    };
    let Some(mut path) = ws.resolve(&rel) else {
        return error(StatusCode::NOT_FOUND, "not found");
    };
    if path.is_dir() {
        // index.html がフォルダ外へのシンボリックリンクの場合に備えて、もう一度検査する
        let index_rel = format!("{}/index.html", rel.trim_end_matches('/'));
        let Some(p) = ws.resolve(index_rel.trim_start_matches('/')) else {
            return error(StatusCode::NOT_FOUND, "not found");
        };
        path = p;
    }
    let Ok(bytes) = std::fs::read(&path) else {
        return error(StatusCode::NOT_FOUND, "not found");
    };

    let is_md = matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("md" | "markdown" | "mdx")
    );
    let mut res = Response::builder().header(header::CACHE_CONTROL, "no-store");
    let body = if is_md {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Markdown内の生HTMLは画像とスタイル以外を読み込ませない（画像はバッジなど外部も許可）
        res = res
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CONTENT_SECURITY_POLICY, MARKDOWN_CSP);
        markdown_document(name, &String::from_utf8_lossy(&bytes))
    } else {
        res = res.header(header::CONTENT_TYPE, mime(&path));
        bytes
    };
    res.body(body).unwrap()
}
