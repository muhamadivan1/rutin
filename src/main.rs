//! Titik masuk program: baca konfigurasi, siapkan logging, jalankan server.

use anyhow::Context;
use rutin::build_app;
use rutin::config::Config;
use rutin::state::AppState;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Muat file .env jika ada. Kalau tidak ada (misalnya di Docker yang
    // memakai env asli), itu bukan error, jadi hasilnya sengaja diabaikan.
    let _ = dotenvy::dotenv();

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

    let app = build_app(AppState::new(pool));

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
