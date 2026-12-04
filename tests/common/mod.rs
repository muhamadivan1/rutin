//! Helper bersama untuk integration test.
//! Setiap test mendapat database SQLite in-memory baru yang kosong,
//! mirip trait `RefreshDatabase` di Laravel.

#![allow(dead_code)] // tidak semua file test memakai semua helper

use std::collections::HashMap;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use rutin::build_app;
use rutin::db::users::{self, User};
use rutin::state::AppState;
use sqlx::SqlitePool;
use tower::ServiceExt;

pub async fn test_pool() -> SqlitePool {
    rutin::db::connect("sqlite::memory:").await.unwrap()
}

pub async fn test_app() -> Router {
    build_app(AppState::new(test_pool().await, false))
}

pub async fn create_user(pool: &SqlitePool, email: &str) -> User {
    users::create(pool, email, "Pengguna Test", "hash-palsu")
        .await
        .unwrap()
}

/// Hasil satu request.
#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub location: Option<String>,
    pub headers: HeaderMap,
    pub body: String,
}

/// "Browser" sederhana untuk test: menyimpan cookie antar request,
/// mirip `$this->actingAs()` + `$this->post()` di Laravel.
pub struct TestClient {
    app: Router,
    pub pool: SqlitePool,
    cookies: HashMap<String, String>,
}

impl TestClient {
    pub async fn new() -> Self {
        Self::with_secure_cookies(false).await
    }

    /// Seperti `new`, dengan pengaturan `SESSION_SECURE` tertentu.
    pub async fn with_secure_cookies(secure: bool) -> Self {
        let pool = test_pool().await;
        let app = build_app(AppState::new(pool.clone(), secure));
        Self {
            app,
            pool,
            cookies: HashMap::new(),
        }
    }

    /// Salinan "browser" ini lengkap dengan cookie-nya, misalnya untuk
    /// mensimulasikan cookie yang dicuri lalu dipakai di tempat lain.
    pub fn clone_with_cookies(&self) -> Self {
        Self {
            app: self.app.clone(),
            pool: self.pool.clone(),
            cookies: self.cookies.clone(),
        }
    }

    /// Nilai cookie session saat ini (jika ada).
    pub fn session_id(&self) -> Option<&str> {
        self.cookies.get("rutin_session").map(String::as_str)
    }

    /// "Browser" kedua yang memakai aplikasi dan database yang sama,
    /// tetapi belum login. Untuk mensimulasikan pengguna lain.
    pub fn fork_without_cookies(&self) -> Self {
        Self {
            app: self.app.clone(),
            pool: self.pool.clone(),
            cookies: HashMap::new(),
        }
    }

    pub async fn get(&mut self, uri: &str) -> TestResponse {
        let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
        self.send(request).await
    }

    /// GET dengan header `Cookie` tertentu, mengabaikan cookie yang tersimpan.
    pub async fn get_with_cookie(&mut self, uri: &str, cookie: &str) -> TestResponse {
        self.cookies.clear();
        let request = Request::builder()
            .uri(uri)
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        self.send(request).await
    }

    pub async fn post_form(&mut self, uri: &str, fields: &[(&str, &str)]) -> TestResponse {
        let body = serde_urlencoded::to_string(fields).unwrap();
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap();
        self.send(request).await
    }

    /// POST form dengan satu header tambahan (misalnya `Referer`).
    pub async fn post_form_with_header(
        &mut self,
        uri: &str,
        fields: &[(&str, &str)],
        (name, value): (&str, &str),
    ) -> TestResponse {
        let body = serde_urlencoded::to_string(fields).unwrap();
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(name, value)
            .body(Body::from(body))
            .unwrap();
        self.send(request).await
    }

    /// POST tanpa body, seperti yang dikirim HTMX (header `HX-Request: true`).
    pub async fn post_htmx(&mut self, uri: &str) -> TestResponse {
        let request = Request::builder()
            .method("POST")
            .uri(uri)
            .header("HX-Request", "true")
            .body(Body::empty())
            .unwrap();
        self.send(request).await
    }

    /// Request REST API: `token` dikirim sebagai `Authorization: Bearer`,
    /// `json` (jika ada) sebagai body `application/json`.
    pub async fn api(
        &mut self,
        method: &str,
        uri: &str,
        token: Option<&str>,
        json: Option<&str>,
    ) -> TestResponse {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match json {
            Some(json) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        self.send(builder.body(body).unwrap()).await
    }

    /// Mendaftar lewat form; setelah ini client dalam keadaan login.
    pub async fn register(&mut self, email: &str, password: &str) -> TestResponse {
        self.post_form(
            "/register",
            &[
                ("display_name", "Ivan"),
                ("email", email),
                ("password", password),
                ("password_confirmation", password),
            ],
        )
        .await
    }

    async fn send(&mut self, mut request: Request<Body>) -> TestResponse {
        if !self.cookies.is_empty() {
            let cookie = self
                .cookies
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("; ");
            request
                .headers_mut()
                .insert(header::COOKIE, cookie.parse().unwrap());
        }

        let response = self.app.clone().oneshot(request).await.unwrap();

        for set_cookie in response.headers().get_all(header::SET_COOKIE) {
            let raw = set_cookie.to_str().unwrap();
            let pair = raw.split(';').next().unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            if value.is_empty() || raw.to_lowercase().contains("max-age=0") {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_string(), value.to_string());
            }
        }

        let status = response.status();
        let location = response
            .headers()
            .get(header::LOCATION)
            .map(|v| v.to_str().unwrap().to_string());
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        TestResponse {
            status,
            location,
            headers,
            body: String::from_utf8(bytes.to_vec()).unwrap(),
        }
    }
}
