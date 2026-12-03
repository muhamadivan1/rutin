//! Hash dan verifikasi password dengan argon2id.
//!
//! Setara `Hash::make()` dan `Hash::check()` di Laravel (yang juga bisa
//! memakai argon2). Hasil hash berformat PHC, misalnya
//! `$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`, sehingga salt dan
//! parameternya ikut tersimpan dan tidak perlu kolom terpisah.
//!
//! Argon2 sengaja dibuat lambat dan boros memori agar sulit ditebak dengan
//! brute force. Karena itu prosesnya dijalankan di `spawn_blocking`: thread
//! khusus untuk pekerjaan berat, supaya thread async yang melayani request
//! lain tidak ikut tertahan.

use anyhow::{Context, anyhow};
use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};

/// Membuat hash dari password.
pub async fn hash(password: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || hash_blocking(&password))
        .await
        .context("task hash password gagal")?
}

/// Memeriksa apakah `password` cocok dengan `hash`.
pub async fn verify(password: String, hash: String) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || verify_blocking(&password, &hash))
        .await
        .context("task verifikasi password gagal")?
}

fn hash_blocking(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| anyhow!("gagal membuat hash password: {err}"))
}

fn verify_blocking(password: &str, hash: &str) -> anyhow::Result<bool> {
    let parsed =
        PasswordHash::new(hash).map_err(|err| anyhow!("format hash tidak valid: {err}"))?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_then_verify() {
        let hashed = hash("rahasia123".to_string()).await.unwrap();
        assert!(hashed.starts_with("$argon2id$"));
        assert!(verify("rahasia123".to_string(), hashed).await.unwrap());
    }

    #[tokio::test]
    async fn wrong_password_does_not_verify() {
        let hashed = hash("rahasia123".to_string()).await.unwrap();
        assert!(!verify("rahasia124".to_string(), hashed).await.unwrap());
    }

    #[tokio::test]
    async fn same_password_gives_different_hashes() {
        // Salt acak: dua pengguna dengan password sama tetap punya hash berbeda.
        let a = hash("rahasia123".to_string()).await.unwrap();
        let b = hash("rahasia123".to_string()).await.unwrap();
        assert_ne!(a, b);
    }

    #[tokio::test]
    async fn invalid_hash_is_an_error() {
        assert!(
            verify("x".to_string(), "bukan-hash".to_string())
                .await
                .is_err()
        );
    }
}
