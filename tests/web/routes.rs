// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::HashSet;
use std::sync::Mutex;

use tokio::sync::Semaphore;
use tokio::sync::broadcast;

use super::*;

fn state() -> Arc<AppState> {
    let (events_tx, _) = broadcast::channel(1);
    Arc::new(AppState {
        root: std::env::current_dir().unwrap(),
        events_tx,
        operation: Arc::new(Semaphore::new(1)),
        files: Mutex::new(HashSet::new()),
    })
}

#[tokio::test]
async fn rejects_empty_search_and_invalid_parameters() {
    let request = SearchRequest {
        query: " ".to_owned(),
        weight: 0.5,
        limit: 24,
        image: None,
        not: None,
    };
    let response = post_search(State(state()), Json(request)).await;
    assert_eq!(
        response.err().map(|error| error.0),
        Some(StatusCode::BAD_REQUEST)
    );

    let request = SearchRequest {
        query: "test".to_owned(),
        weight: 2.0,
        limit: 24,
        image: None,
        not: None,
    };
    let response = post_search(State(state()), Json(request)).await;
    assert_eq!(
        response.err().map(|error| error.0),
        Some(StatusCode::BAD_REQUEST)
    );
}

#[tokio::test]
async fn rejects_files_that_were_not_search_results() {
    let request = FileRequest {
        path: PathBuf::from("Cargo.toml"),
    };
    let response = get_file(State(state()), Query(request), HeaderMap::new()).await;
    assert_eq!(
        response.err().map(|error| error.0),
        Some(StatusCode::FORBIDDEN)
    );
}

#[test]
fn preview_type_comes_from_the_file_bytes() {
    assert_eq!(preview_content_type(b"\x89PNG\r\n\x1A\n"), "image/png");
    assert_eq!(
        preview_content_type(b"no image here"),
        "application/octet-stream"
    );
}
