//! Konfigurasi aplikasi yang dibaca dari environment variable.
//!
//! Mirip `config/app.php` + `env()` di Laravel, tetapi nilainya langsung
//! di-parse ke tipe yang tepat (`IpAddr`, `u16`). Kalau formatnya salah,
//! aplikasi gagal start dengan pesan yang jelas, bukan error di tengah jalan.

use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;

/// Error saat membaca konfigurasi.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {name} tidak valid: {value:?}")]
    Invalid { name: &'static str, value: String },
}

/// Seluruh konfigurasi yang dibutuhkan aplikasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub session_secure: bool,
}

impl Config {
    /// Membaca konfigurasi dari environment variable proses.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Membaca konfigurasi lewat fungsi `lookup`.
    ///
    /// Dipisah dari `from_env` supaya bisa dites tanpa mengubah
    /// environment variable asli (yang dipakai bersama oleh semua test).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Ok(Self {
            host: parse_or(&lookup, "APP_HOST", "127.0.0.1")?,
            port: parse_or(&lookup, "APP_PORT", "3000")?,
            database_url: parse_or(&lookup, "DATABASE_URL", "sqlite://rutin.db")?,
            session_secure: parse_or(&lookup, "SESSION_SECURE", "false")?,
        })
    }

    /// Alamat lengkap (host + port) untuk dipakai server.
    pub fn addr(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }
}

/// Ambil nilai `name`, pakai `default` jika tidak ada, lalu parse ke tipe `T`.
fn parse_or<T: FromStr>(
    lookup: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: &str,
) -> Result<T, ConfigError> {
    let value = lookup(name).unwrap_or_else(|| default.to_string());
    value
        .parse()
        .map_err(|_| ConfigError::Invalid { name, value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name| map.get(name).cloned()
    }

    #[test]
    fn uses_defaults_when_env_is_empty() {
        let config = Config::from_lookup(lookup_from(&[])).unwrap();
        assert_eq!(config.addr().to_string(), "127.0.0.1:3000");
        assert_eq!(config.database_url, "sqlite://rutin.db");
        assert!(!config.session_secure);
    }

    #[test]
    fn rejects_invalid_boolean() {
        let err = Config::from_lookup(lookup_from(&[("SESSION_SECURE", "ya")])).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "SESSION_SECURE",
                ..
            }
        ));
    }

    #[test]
    fn reads_values_from_env() {
        let config = Config::from_lookup(lookup_from(&[
            ("APP_HOST", "0.0.0.0"),
            ("APP_PORT", "8080"),
        ]))
        .unwrap();
        assert_eq!(config.addr().to_string(), "0.0.0.0:8080");
    }

    #[test]
    fn rejects_invalid_port() {
        let err = Config::from_lookup(lookup_from(&[("APP_PORT", "tiga ribu")])).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "APP_PORT",
                ..
            }
        ));
    }
}
