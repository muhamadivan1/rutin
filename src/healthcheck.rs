//! Perintah `rutin healthcheck`: memeriksa server yang sedang berjalan.
//!
//! Dipakai `HEALTHCHECK` di Docker. Image runtime sengaja tidak memasang
//! `curl` (lebih kecil, lebih sedikit celah keamanan), jadi binary ini
//! sendiri yang mengirim `GET /health` lewat TCP biasa.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

const TIMEOUT: Duration = Duration::from_secs(3);

/// Alamat yang dihubungi. Server yang mendengarkan di `0.0.0.0`
/// (semua alamat) dihubungi lewat `127.0.0.1`.
pub fn target(listen: SocketAddr) -> SocketAddr {
    let ip = match listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, listen.port())
}

/// Mengirim `GET /health` dan berhasil hanya jika server membalas 200.
pub async fn probe(addr: SocketAddr) -> anyhow::Result<()> {
    let response = timeout(TIMEOUT, request(addr))
        .await
        .context("server tidak membalas dalam 3 detik")??;

    let status_line = response.lines().next().unwrap_or_default();
    // Contoh: "HTTP/1.1 200 OK"
    match status_line.split_whitespace().nth(1) {
        Some("200") => Ok(()),
        _ => bail!("health check gagal: {status_line:?}"),
    }
}

async fn request(addr: SocketAddr) -> anyhow::Result<String> {
    let mut stream = TcpStream::connect(addr)
        .await
        .with_context(|| format!("tidak bisa terhubung ke {addr}"))?;
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await?;

    let mut buffer = Vec::new();
    stream.read_to_end(&mut buffer).await?;
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unspecified_address_becomes_localhost() {
        let listen: SocketAddr = "0.0.0.0:3000".parse().unwrap();
        assert_eq!(target(listen), "127.0.0.1:3000".parse().unwrap());

        let listen: SocketAddr = "[::]:3000".parse().unwrap();
        assert_eq!(target(listen), "[::1]:3000".parse().unwrap());
    }

    #[test]
    fn specific_address_is_kept() {
        let listen: SocketAddr = "192.168.1.5:8080".parse().unwrap();
        assert_eq!(target(listen), listen);
    }
}
