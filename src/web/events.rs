// SPDX-License-Identifier: AGPL-3.0-only
//! Server-Sent Events streaming index progress.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::response::sse::Event;
use axum::response::sse::KeepAlive;
use axum::response::sse::Sse;
use futures_util::stream::Stream;
use futures_util::stream::poll_fn;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;

use super::AppState;

// ── Constants ────────────────────────────────────────────────────────────────
const CLIENT_BACKLOG: usize = 32;
const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(15);

// ── Types ────────────────────────────────────────────────────────────────────
type ProgressEvent = Result<Event, Infallible>;

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) async fn sse_events(
    State(state): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = ProgressEvent>> {
    let source = state.events_tx.subscribe();
    let (sender, mut receiver) = mpsc::channel(CLIENT_BACKLOG);
    tokio::spawn(forward_progress(source, sender));

    let stream = poll_fn(move |context| receiver.poll_recv(context));
    let keep_alive = KeepAlive::new().interval(KEEP_ALIVE_INTERVAL).text("ping");
    Sse::new(stream).keep_alive(keep_alive)
}

// ── Helpers ──────────────────────────────────────────────────────────────────
async fn forward_progress(
    mut source: broadcast::Receiver<String>,
    sender: mpsc::Sender<ProgressEvent>,
) {
    loop {
        let text = match source.recv().await {
            Ok(text) => text,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => break,
        };
        let event = Event::default().event("snapshot").data(text);
        if sender.send(Ok(event)).await.is_err() {
            break;
        }
    }
}
