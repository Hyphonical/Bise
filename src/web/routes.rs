// SPDX-License-Identifier: AGPL-3.0-only
//! REST handlers for status, search and indexing.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use axum::Json;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;
use image::ImageFormat;
use serde::Deserialize;
use serde::Serialize;
use tokio::sync::OwnedSemaphorePermit;

use crate::cli::ColorChoice;
use crate::cli::IndexConfig;
use crate::cli::IndexFlags;
use crate::cli::SearchConfig;
use crate::engine;
use crate::video;
use crate::web::AppState;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Serialize)]
pub(crate) struct StatusPayload {
    ok: bool,
    root: String,
}

#[rustfmt::skip]
#[derive(Deserialize)]
pub(crate) struct SearchRequest {
    query:  String,
    weight: f64,
    limit:  usize,
    image:  Option<Vec<u8>>,
    not:    Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct FileRequest {
    path: PathBuf,
}

#[derive(Serialize)]
pub(super) struct ErrorPayload {
    error: String,
}

#[derive(Serialize)]
pub(super) struct SearchResponse {
    results: Vec<engine::SearchHit>,
}

#[derive(Serialize)]
#[rustfmt::skip]
pub(super) struct IndexResponse {
    ok:      bool,
    counts:  engine::MediaCounts,
    warning: Option<String>,
}

type ApiError = (StatusCode, Json<ErrorPayload>);

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) async fn get_status(State(state): State<Arc<AppState>>) -> Json<StatusPayload> {
    Json(StatusPayload {
        ok: true,
        root: state.root.display().to_string(),
    })
}

pub(crate) async fn post_search(
    State(state): State<Arc<AppState>>,
    Json(body): Json<SearchRequest>,
) -> Result<Json<SearchResponse>, ApiError> {
    if body.query.trim().is_empty() && body.image.as_ref().is_none_or(Vec::is_empty) {
        return Err(error(StatusCode::BAD_REQUEST, "query or image is required"));
    }

    if !(0.0..=1.0).contains(&body.weight) || !(1..=100).contains(&body.limit) {
        return Err(error(StatusCode::BAD_REQUEST, "invalid weight or limit"));
    }

    let permit = begin_operation(&state)?;
    let config = SearchConfig {
        query: (!body.query.trim().is_empty()).then_some(body.query),
        image: None,
        path: Some(state.root.clone()),
        weight: body.weight,
        not: body.not.filter(|text| !text.trim().is_empty()),
        limit: body.limit,
        color: ColorChoice::Never,
    };

    let results = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        engine::search(&config, body.image.as_deref())
    })
    .await
    .map_err(logged_internal)?
    .map_err(logged_internal)?;

    remember_result_files(&state, &results)?;

    Ok(Json(SearchResponse { results }))
}

pub(crate) async fn post_index(
    State(state): State<Arc<AppState>>,
) -> Result<Json<IndexResponse>, ApiError> {
    let permit = begin_operation(&state)?;
    let root = state.root.clone();
    let events = state.events_tx.clone();

    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let config = IndexConfig {
            path: Some(root),
            flags: IndexFlags::default(),
            color: ColorChoice::Never,
        };

        engine::run_index_with_progress(&config, &|text| {
            let _ = events.send(text);
        })
    })
    .await
    .map_err(logged_internal)?;

    let _ = state.events_tx.send(String::new());
    let summary = result.map_err(logged_internal)?;

    Ok(Json(IndexResponse {
        ok: true,
        counts: summary.counts,
        warning: summary.video_warning,
    }))
}

pub(crate) async fn get_file(
    State(state): State<Arc<AppState>>,
    Query(request): Query<FileRequest>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let path = std::fs::canonicalize(&request.path).map_err(|error| {
        eprintln!("{}: {error}", request.path.display());
        self::error(StatusCode::NOT_FOUND, "file not found")
    })?;
    let allowed = state.files.lock().map_err(internal)?.contains(&path);
    if !allowed || !path.starts_with(&state.root) {
        return Err(error(StatusCode::FORBIDDEN, "file is not a search result"));
    }
    if let Some(response) = video::response(&path, &headers)
        .await
        .map_err(logged_internal)?
    {
        return Ok(response);
    }
    let bytes = tokio::task::spawn_blocking(move || {
        std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
    })
    .await
    .map_err(logged_internal)?
    .map_err(logged_internal)?;
    let content_type = preview_content_type(&bytes);
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn begin_operation(state: &AppState) -> Result<OwnedSemaphorePermit, ApiError> {
    Arc::clone(&state.operation)
        .try_acquire_owned()
        .map_err(|_| error(StatusCode::CONFLICT, "another operation is running"))
}

fn remember_result_files(state: &AppState, results: &[engine::SearchHit]) -> Result<(), ApiError> {
    let mut files = state.files.lock().map_err(internal)?;
    for hit in results {
        if let Ok(path) = std::fs::canonicalize(&hit.path)
            && path.starts_with(&state.root)
        {
            files.insert(path);
        }
    }
    Ok(())
}

#[rustfmt::skip]
fn preview_content_type(bytes: &[u8]) -> &'static str {
    match crate::indexer::sniff_image(bytes) {
        Some(ImageFormat::Jpeg) => "image/jpeg",
        Some(ImageFormat::Png)  => "image/png",
        Some(ImageFormat::Gif)  => "image/gif",
        Some(ImageFormat::WebP) => "image/webp",
        Some(ImageFormat::Bmp)  => "image/bmp",
        Some(ImageFormat::Tiff) => "image/tiff",
        _                      => "application/octet-stream",
    }
}

fn logged_internal(error: impl std::fmt::Display) -> ApiError {
    eprintln!("{error:#}");
    internal(error)
}

pub(super) fn error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(ErrorPayload {
            error: message.into(),
        }),
    )
}

fn internal(error: impl std::fmt::Display) -> ApiError {
    self::error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

#[cfg(test)]
#[path = "../../tests/web/routes.rs"]
mod tests;
