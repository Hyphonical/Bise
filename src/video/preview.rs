// SPDX-License-Identifier: AGPL-3.0-only

use std::io;
use std::io::SeekFrom;
use std::ops::Range;
use std::path::Path;

use axum::body::Body;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::Response;
use futures_util::stream::poll_fn;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncSeekExt;
use tokio::sync::mpsc;

use super::container::content_type;

// ── Constants ────────────────────────────────────────────────────────────────
const HEADER_BYTES: u64 = 512;
const CHUNK_BYTES: u64 = 64 * 1024;

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) async fn response(path: &Path, headers: &HeaderMap) -> anyhow::Result<Option<Response>> {
    let mut file = File::open(path).await?;
    if !file.metadata().await?.is_file() {
        return Ok(None);
    }
    let mut header_bytes = Vec::new();
    (&mut file)
        .take(HEADER_BYTES)
        .read_to_end(&mut header_bytes)
        .await?;
    let Some(content_type) = content_type(&header_bytes) else {
        return Ok(None);
    };
    let length = file.metadata().await?.len();
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::ACCEPT_RANGES, "bytes");
    let range = if let Some(value) = headers.get(header::RANGE) {
        let Some(range) = value
            .to_str()
            .ok()
            .and_then(|value| byte_range(value, length))
        else {
            let response = response
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{length}"))
                .body(Body::empty())?;
            return Ok(Some(response));
        };
        let (start, end) = (range.start, range.end - 1);
        response = response.status(StatusCode::PARTIAL_CONTENT).header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{length}"),
        );
        range
    } else {
        0..length
    };

    file.seek(SeekFrom::Start(range.start)).await?;
    let bytes = range.end - range.start;
    Ok(Some(
        response
            .header(header::CONTENT_LENGTH, bytes)
            .body(body(file, bytes))?,
    ))
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn byte_range(value: &str, length: u64) -> Option<Range<u64>> {
    if length == 0 {
        return None;
    }
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        return (suffix > 0).then(|| length.saturating_sub(suffix)..length);
    }
    let start = start.parse().ok()?;
    let end = if end.is_empty() {
        length - 1
    } else {
        end.parse::<u64>().ok()?.min(length - 1)
    };
    (start <= end).then(|| start..end + 1)
}

fn body(mut file: File, mut remaining: u64) -> Body {
    let (sender, mut receiver) = mpsc::channel(2);
    tokio::spawn(async move {
        while remaining != 0 {
            let Ok(permit) = sender.reserve().await else {
                break;
            };
            let bytes = remaining.min(CHUNK_BYTES);
            let size = match usize::try_from(bytes) {
                Ok(size) => size,
                Err(error) => {
                    permit.send(Err(io::Error::other(error)));
                    break;
                }
            };
            let mut chunk = vec![0; size];
            if let Err(error) = file.read_exact(&mut chunk).await {
                permit.send(Err(error));
                break;
            }
            permit.send(Ok::<_, io::Error>(chunk));
            remaining -= bytes;
        }
    });
    Body::from_stream(poll_fn(move |context| receiver.poll_recv(context)))
}

#[cfg(test)]
#[path = "../../tests/video/preview.rs"]
mod tests;
