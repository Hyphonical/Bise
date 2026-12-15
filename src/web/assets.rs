// SPDX-License-Identifier: AGPL-3.0-only
//! Serves the NSH web build embedded in Bise.

use std::borrow::Cow;

use axum::body::Body;
use axum::extract::Request;
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;
use rust_embed::RustEmbed;

use super::routes;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(RustEmbed)]
#[folder = "nsh/.nsh/out/web"]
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

    let asset = path.trim_start_matches('/');
    let asset = if asset.is_empty() || !asset.rsplit('/').next().unwrap_or("").contains('.') {
        "index.html"
    } else {
        asset
    };

    match Assets::get(asset) {
        Some(file) => serve_asset(asset, file.data),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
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
        "wasm" => "application/wasm",
        "webmanifest" => "application/manifest+json",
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

fn serve_asset(path: &str, data: Cow<'static, [u8]>) -> Response {
    let cache = match path {
        "index.html" | "manifest.webmanifest" => "no-cache",
        _ => "public, max-age=31536000, immutable",
    };
    let bytes = match data {
        Cow::Borrowed(bytes) => axum::body::Bytes::from_static(bytes),
        Cow::Owned(bytes) => axum::body::Bytes::from(bytes),
    };
    (
        [
            (header::CONTENT_TYPE, mime_for(path)),
            (header::CACHE_CONTROL, cache),
        ],
        Body::from(bytes),
    )
        .into_response()
}
