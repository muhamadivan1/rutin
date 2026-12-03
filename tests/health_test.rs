//! Integration test: memanggil aplikasi lewat HTTP tanpa membuka port.
//! Mirip `$this->get('/health')->assertOk()` di Laravel.

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn get(uri: &str) -> axum::response::Response {
    common::test_app()
        .await
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn health_returns_ok_json() {
    let response = get("/health").await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
}

#[tokio::test]
async fn index_redirects_guest_to_login() {
    let response = get("/").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(response.headers()["location"], "/login");
}

#[tokio::test]
async fn unknown_route_returns_404() {
    let response = get("/tidak-ada").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
