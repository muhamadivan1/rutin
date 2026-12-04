//! Titik masuk program: baca konfigurasi, siapkan logging, jalankan server.

use anyhow::Context;
use rutin::build_app;
use rutin::config::Config;
use rutin::state::AppState;
use std::time::Duration;
use tokio::net::TcpListener;
use tower_sessions::ExpiredDeletion;
use tower_sessions_sqlx_store::SqliteStore;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Muat file .env jika ada. Kalau tidak ada (misalnya di Docker yang
    // memakai env asli), itu bukan error, jadi hasilnya sengaja diabaikan.
    let _ = dotenvy::dotenv();

    // `rutin healthcheck`: periksa server yang sudah berjalan, lalu keluar.
    // Exit code 0 = sehat, 1 = bermasalah (dibaca Docker HEALTHCHECK).
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let config = Config::from_env().context("gagal membaca konfigurasi")?;
        return rutin::healthcheck::probe(rutin::healthcheck::target(config.addr())).await;
    }

    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("rutin=debug,tower_http=info")),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env().context("gagal membaca konfigurasi")?;
    let addr = config.addr();

    let pool = rutin::db::connect(&config.database_url).await?;
    tracing::info!("database siap: {}", config.database_url);

    // Tugas latar belakang: hapus session kedaluwarsa setiap jam.
    let session_store = SqliteStore::new(pool.clone());
    tokio::spawn(async move {
        if let Err(err) = session_store
            .continuously_delete_expired(Duration::from_secs(60 * 60))
            .await
        {
            tracing::error!(error = ?err, "pembersih session berhenti");
        }
    });

    let app = build_app(AppState::new(pool, config.session_secure));

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("gagal membuka port {addr}"))?;
    tracing::info!("Rutin berjalan di http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server berhenti karena error")?;

    Ok(())
}

/// Selesai saat menerima Ctrl+C, atau SIGTERM di Linux (dikirim `docker stop`).
/// Server lalu menyelesaikan request yang sedang berjalan sebelum mati.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::error!(error = ?err, "gagal memasang handler Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(err) => {
                tracing::error!(error = ?err, "gagal memasang handler SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("mematikan server...");
}
