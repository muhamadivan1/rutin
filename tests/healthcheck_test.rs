//! Test perintah `rutin healthcheck` terhadap server sungguhan
//! (port acak di 127.0.0.1), bukan lewat `oneshot` seperti test lain.

mod common;

use rutin::healthcheck;
use tokio::net::TcpListener;

#[tokio::test]
async fn probe_succeeds_against_running_server() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = common::test_app().await;
    tokio::spawn(async move { axum::serve(listener, app).await });

    healthcheck::probe(addr).await.unwrap();
}

#[tokio::test]
async fn probe_fails_when_nothing_listens() {
    // Ambil port kosong, lalu tutup lagi supaya tidak ada yang mendengarkan.
    let addr = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap()
    };

    let error = healthcheck::probe(addr).await.unwrap_err();
    assert!(
        error.to_string().contains("tidak bisa terhubung"),
        "{error:#}"
    );
}

#[tokio::test]
async fn probe_fails_on_non_200_response() {
    // Server palsu yang selalu membalas 500.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = axum::Router::new().route(
        "/health",
        axum::routing::get(|| async { axum::http::StatusCode::INTERNAL_SERVER_ERROR }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await });

    let error = healthcheck::probe(addr).await.unwrap_err();
    assert!(error.to_string().contains("500"), "{error:#}");
}
