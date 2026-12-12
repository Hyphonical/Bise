// SPDX-License-Identifier: AGPL-3.0-only
//! Axum HTTP/SSE server and embedded UI assets.

mod assets;
mod auth;
mod events;
mod routes;

use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::HeaderMap;
use axum::http::Method;
use axum::http::Request;
use axum::http::StatusCode;
use axum::middleware;
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::get;
use axum::routing::post;
use tokio::net::TcpListener;
use tokio::runtime::Builder;
use tokio::runtime::Runtime;
use tokio::sync::Semaphore;
use tokio::sync::broadcast;

use crate::cli::FOREGROUND;
use crate::cli::ServeConfig;
use crate::cli::Term;

// ── Constants ────────────────────────────────────────────────────────────────
const EVENT_BACKLOG: usize = 32;
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
#[derive(Debug)]
pub(crate) struct AppState {
    root:      PathBuf,
    events_tx: broadcast::Sender<String>,
    operation: Arc<Semaphore>,
    files:     Mutex<HashSet<PathBuf>>,
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn run_blocking(config: &ServeConfig) -> anyhow::Result<()> {
    runtime()?.block_on(run(config))
}

pub(crate) fn start_desktop() -> anyhow::Result<SocketAddr> {
    let root = crate::store::requested_root(None)?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let address = listener.local_addr()?;

    std::thread::spawn(move || {
        if let Err(error) = serve_desktop(listener, root, address) {
            eprintln!("desktop server failed: {error:#}");
        }
    });

    Ok(address)
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn runtime() -> std::io::Result<Runtime> {
    Builder::new_multi_thread().enable_all().build()
}

fn serve_desktop(
    listener: std::net::TcpListener,
    root: PathBuf,
    address: SocketAddr,
) -> anyhow::Result<()> {
    runtime()?.block_on(async {
        let listener = TcpListener::from_std(listener)?;
        axum::serve(listener, app(root, address)).await?;
        Ok(())
    })
}

fn app(root: PathBuf, address: SocketAddr) -> Router {
    let (events_tx, _) = broadcast::channel(EVENT_BACKLOG);
    let state = Arc::new(AppState {
        root,
        events_tx,
        operation: Arc::new(Semaphore::new(1)),
        files: Mutex::new(HashSet::new()),
    });

    Router::new()
        .route("/api/status", get(routes::get_status))
        .route("/api/search", post(routes::post_search))
        .route("/api/index", post(routes::post_index))
        .route("/api/file", get(routes::get_file))
        .route("/api/events", get(events::sse_events))
        .fallback(assets::spa_or_asset)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn(move |request, next| {
            guard(request, next, address)
        }))
        .with_state(state)
}

async fn guard(
    request: Request<axum::body::Body>,
    next: Next,
    address: SocketAddr,
) -> Result<Response, StatusCode> {
    if !allowed_request(request.headers(), request.method(), address) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(next.run(request).await)
}

fn allowed_request(headers: &HeaderMap, method: &Method, address: SocketAddr) -> bool {
    let host = header_text(headers, "host").unwrap_or("");
    let expected = format!("127.0.0.1:{}", address.port());
    let localhost = format!("localhost:{}", address.port());
    if host != expected && host != localhost {
        return false;
    }

    if let Some(origin) = headers.get("origin")
        && origin.to_str().ok() != Some(format!("http://{host}").as_str())
    {
        return false;
    }

    if header_text(headers, "sec-fetch-site") == Some("cross-site") {
        return false;
    }

    *method != Method::POST
        || header_text(headers, "content-type")
            .is_some_and(|value| value.starts_with("application/json"))
}

fn header_text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

async fn run(config: &ServeConfig) -> anyhow::Result<()> {
    if !auth::check_host(&config.host) {
        anyhow::bail!("host must be localhost");
    }

    let root = crate::store::requested_root(config.path.as_deref())?;
    let addr = SocketAddr::from(([127, 0, 0, 1], config.port));
    let listener = TcpListener::bind(addr).await?;
    let address = listener.local_addr()?;
    let term = Term::stderr(config.color);
    let mut stderr = std::io::stderr().lock();

    term.rule(&mut stderr, "Serve");
    term.row(
        &mut stderr,
        "address",
        &format!("http://{address}"),
        FOREGROUND,
    );
    let label = term.path_label(&root, &root.display().to_string());
    term.row(&mut stderr, "root", &label, FOREGROUND);

    if config.open
        && let Err(error) = open::that(format!("http://{address}/"))
    {
        term.warn(&mut stderr, &format!("browser open failed: {error}"));
    }

    axum::serve(listener, app(root, address)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn rejects_cross_origin_and_rebound_requests() {
        let address = SocketAddr::from(([127, 0, 0, 1], 5173));
        let mut headers = HeaderMap::new();
        headers.insert("host", HeaderValue::from_static("127.0.0.1:5173"));
        headers.insert("content-type", HeaderValue::from_static("application/json"));
        assert!(allowed_request(&headers, &Method::POST, address));

        headers.insert("origin", HeaderValue::from_static("https://example.com"));
        assert!(!allowed_request(&headers, &Method::POST, address));
        headers.remove("origin");
        headers.insert("host", HeaderValue::from_static("evil.example:5173"));
        assert!(!allowed_request(&headers, &Method::GET, address));
        headers.insert("host", HeaderValue::from_static("127.0.0.1:5173"));
        headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        assert!(!allowed_request(&headers, &Method::GET, address));
        headers.remove("sec-fetch-site");
        headers.insert("content-type", HeaderValue::from_static("text/plain"));
        assert!(!allowed_request(&headers, &Method::POST, address));
    }
}
