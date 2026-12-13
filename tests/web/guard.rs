// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::HeaderValue;

use super::*;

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
