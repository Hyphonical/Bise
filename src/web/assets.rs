// SPDX-License-Identifier: AGPL-3.0-only
//! Embedded UI assets with debug disk fallback.

use axum::body::Body;
use axum::extract::Request;
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;
use rust_embed::RustEmbed;

use super::routes;

// ── Constants ────────────────────────────────────────────────────────────────
const FALLBACK_INDEX_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Bise</title>
<style>
body { background:#141414; color:#e4e4c4; font-family:ui-monospace,monospace; display:grid; place-items:center; min-height:100vh; margin:0; }
main { max-width:34rem; padding:2rem; border:1px solid #313131; border-radius:8px; background:#181818; }
h1 { margin:0 0 0.5rem; font-size:1.25rem; color:#ffffd4; }
p { margin:0; color:#778385; line-height:1.5; font-size:0.9rem; }
</style>
</head>
<body><main><h1>Bise Server</h1><p>API is running. Build ui/ before compiling to embed the web interface.</p></main></body>
</html>"#;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(RustEmbed)]
#[folder = "ui/dist"]
struct Assets;

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) async fn spa_or_asset(request: Request) -> Response {
    if *request.method() != Method::GET && *request.method() != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }

    let path = request.uri().path();
    if path.starts_with("/api/") {
        return routes::error(StatusCode::NOT_FOUND, "not found").into_response();
    }

    if let Some((mime, bytes)) = find_asset(path) {
        return serve_bytes(mime, bytes);
    }

    if path == "/" || !path.rsplit('/').next().unwrap_or("").contains('.') {
        return serve_index();
    }

    StatusCode::NOT_FOUND.into_response()
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn find_asset(path: &str) -> Option<(&'static str, axum::body::Bytes)> {
    let clean = path.trim_start_matches('/');
    #[cfg(debug_assertions)]
    if let Some(bytes) = disk_asset(clean) {
        let mime = mime_for(clean);
        return Some((mime, bytes));
    }

    Assets::get(clean).map(|file| (mime_for(clean), axum::body::Bytes::from(file.data.to_vec())))
}

#[cfg(debug_assertions)]
fn disk_asset(clean: &str) -> Option<axum::body::Bytes> {
    let disk = std::path::Path::new("ui/dist").join(clean);
    std::fs::read(disk).ok().map(Into::into)
}

fn mime_for(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn serve_index() -> Response {
    match find_asset("index.html") {
        Some((mime, bytes)) => serve_bytes(mime, bytes),
        None => asset_response(
            "text/html; charset=utf-8",
            "no-cache",
            Body::from(FALLBACK_INDEX_HTML),
        ),
    }
}

fn serve_bytes(mime: &'static str, bytes: axum::body::Bytes) -> Response {
    let immutable = mime.starts_with("font/") || mime.starts_with("image/");
    let cache = if immutable {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=3600"
    };

    asset_response(mime, cache, Body::from(bytes))
}

fn asset_response(mime: &'static str, cache: &'static str, body: Body) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, cache)
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
