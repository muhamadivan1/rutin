//! Pembuatan dan hash token REST API.
//!
//! Token berbentuk `rutin_` + 64 karakter heksadesimal (32 byte acak dari
//! sistem operasi). Karena sudah sepenuhnya acak dan panjang, token cukup
//! di-hash dengan SHA-256 yang cepat. Argon2 (yang sengaja lambat) hanya
//! diperlukan untuk password buatan manusia yang mudah ditebak.

use std::fmt::Write;

use argon2::password_hash::rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

pub const PREFIX: &str = "rutin_";

/// Panjang bagian token yang ditampilkan di daftar token, misalnya `rutin_3f9a1c`.
pub const DISPLAY_PREFIX_LEN: usize = PREFIX.len() + 6;

/// Membuat token baru yang belum pernah ada.
pub fn generate() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    format!("{PREFIX}{}", to_hex(&bytes))
}

/// Hash yang disimpan di database (64 karakter heksadesimal).
pub fn hash(token: &str) -> String {
    to_hex(&Sha256::digest(token.as_bytes()))
}

/// Bagian awal token untuk ditampilkan, aman karena terlalu pendek untuk ditebak.
pub fn display_prefix(token: &str) -> &str {
    token.get(..DISPLAY_PREFIX_LEN).unwrap_or(token)
}

/// Format cepat yang wajib dipenuhi sebelum menyentuh database.
pub fn looks_valid(token: &str) -> bool {
    token
        .strip_prefix(PREFIX)
        .is_some_and(|rest| rest.len() == 64 && rest.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            // Menulis ke String tidak pernah gagal, jadi hasilnya boleh diabaikan.
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tokens_have_expected_shape_and_are_unique() {
        let a = generate();
        let b = generate();
        assert!(looks_valid(&a), "{a}");
        assert_eq!(a.len(), PREFIX.len() + 64);
        assert_ne!(a, b);
    }

    #[test]
    fn hash_is_deterministic_sha256_hex() {
        // SHA-256 dari string kosong (nilai standar).
        assert_eq!(
            hash(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let token = generate();
        assert_eq!(hash(&token), hash(&token));
        assert_ne!(hash(&token), token);
    }

    #[test]
    fn display_prefix_is_short() {
        let token = generate();
        assert_eq!(display_prefix(&token).len(), DISPLAY_PREFIX_LEN);
        assert!(token.starts_with(display_prefix(&token)));
        assert_eq!(display_prefix("abc"), "abc");
    }

    #[test]
    fn malformed_tokens_are_rejected() {
        assert!(!looks_valid(""));
        assert!(!looks_valid("rutin_"));
        assert!(!looks_valid(&format!("other_{}", "a".repeat(64))));
        assert!(!looks_valid(&format!("rutin_{}", "g".repeat(64))));
        assert!(!looks_valid(&format!("rutin_{}", "a".repeat(63))));
    }
}
