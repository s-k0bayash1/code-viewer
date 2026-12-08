//! プレビュー用の `cvfile://localhost/<相対パス>` を処理する。
//! HTMLや画像はそのまま返し、Markdownは描画済みのHTML文書にして返す。
//! プレビューはsandbox付きiframeで表示し、アプリ本体（tauri://）とは別オリジンになる。
//!
//! Markdown中のmermaidは、同梱したmermaidをiframe内で動かして図にする。
//! iframeはスクリプトを許可するが、CSPのnonceで同梱スクリプトだけを実行させ、
//! Markdownに書かれたスクリプトやイベント属性は実行させない。

use std::borrow::Cow;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use percent_encoding::percent_decode_str;
use tauri::http::{header, Request, Response, StatusCode};

use crate::Workspace;

const TOKENS_CSS: &str = include_str!("../../ui/tokens.css");
const MARKDOWN_CSS: &str = include_str!("../../ui/markdown.css");
/// 同梱のmermaid（`scripts/update_mermaid.sh` で更新する）。gzipのまま埋め込み、初回に展開する。
const MERMAID_GZ: &[u8] = include_bytes!("../assets/mermaid.min.js.gz");
const MERMAID_INIT: &str = "mermaid.initialize({startOnLoad:false,securityLevel:'strict',\
     theme:matchMedia('(prefers-color-scheme: dark)').matches?'dark':'default'});\
     mermaid.run({querySelector:'pre.mermaid'});";

fn mermaid_js() -> &'static [u8] {
    static JS: OnceLock<Vec<u8>> = OnceLock::new();
    JS.get_or_init(|| {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(MERMAID_GZ)
            .read_to_end(&mut out)
            .expect("同梱のmermaidを展開できません");
        out
    })
}

/// 推測できない使い捨ての値（CSPのnonce用）
fn nonce() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    h.write_u128(now.as_nanos());
    format!("{:016x}", h.finish())
}

/// Markdown内の生HTMLには画像とスタイル以外を読み込ませない（画像はバッジなど外部も許可）。
/// スクリプトはnonceの付いた同梱のものだけを許可する。
fn markdown_csp(nonce: Option<&str>) -> String {
    let script = match nonce {
        Some(n) => format!("'nonce-{n}'"),
        None => "'none'".to_string(),
    };
    format!(
        "default-src 'none'; img-src cvfile: data: https: http:; \
         style-src 'unsafe-inline' cvfile:; media-src cvfile: https:; font-src data:; \
         script-src {script}"
    )
}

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

type Res = Response<Cow<'static, [u8]>>;

fn error(status: StatusCode, msg: &str) -> Res {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Owned(msg.as_bytes().to_vec()))
        .unwrap()
}

/// 描画済みのHTML文書と、そのCSPを返す
fn markdown_document(title: &str, src: &str) -> (Vec<u8>, String) {
    let md = cv_core::render_markdown(src);
    let nonce = md.has_mermaid.then(nonce);
    let csp = markdown_csp(nonce.as_deref());
    let mut t = String::new();
    cv_core::highlight::escape_html(title, &mut t);
    let scripts = match &nonce {
        Some(n) => format!(
            "<script nonce=\"{n}\" src=\"cvasset://localhost/mermaid.js\"></script>\
             <script nonce=\"{n}\">{MERMAID_INIT}</script>"
        ),
        None => String::new(),
    };
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <title>{t}</title><style>{TOKENS_CSS}\n{MARKDOWN_CSS}</style></head>\
         <body><article class=\"markdown-body\">{}</article>{scripts}</body></html>",
        md.html
    );
    (html.into_bytes(), csp)
}

/// アプリに同梱したファイルを返す `cvasset://localhost/<名前>`
pub fn respond_asset(request: &Request<Vec<u8>>) -> Res {
    match request.uri().path() {
        "/mermaid.js" => Response::builder()
            .header(header::CONTENT_TYPE, "text/javascript; charset=utf-8")
            .header(header::CACHE_CONTROL, "max-age=31536000, immutable")
            .body(Cow::Borrowed(mermaid_js()))
            .unwrap(),
        _ => error(StatusCode::NOT_FOUND, "not found"),
    }
}

pub fn respond(ws: Option<&Workspace>, request: &Request<Vec<u8>>) -> Res {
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
        let (html, csp) = markdown_document(name, &String::from_utf8_lossy(&bytes));
        res = res
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CONTENT_SECURITY_POLICY, csp);
        html
    } else {
        res = res.header(header::CONTENT_TYPE, mime(&path));
        bytes
    };
    res.body(Cow::Owned(body)).unwrap()
}
