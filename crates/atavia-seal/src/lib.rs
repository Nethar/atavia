//! Šifrování a base64 pro zaheslovaný web (`atavia-core`, `web/site/lock.rs`).
//!
//! Samostatný balíček jen kvůli rychlosti ladicího sestavení: generický kód knihoven `aes-gcm`
//! a `pbkdf2` se překládá až tam, kde se použije, takže nastavení `opt-level` u nich nepomáhá.
//! Tady ho má celý balíček (viz `Cargo.toml` v kořeni), uložení 65 MB webu tak netrvá 15 sekund.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

pub use aes_gcm::Error;

/// Šifra AES-256-GCM s jedním klíčem.
pub struct Cipher(Aes256Gcm);

impl Cipher {
    /// Klíč z hesla: PBKDF2-HMAC-SHA256.
    pub fn from_password(password: &str, salt: &[u8], iterations: u32) -> Self {
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), salt, iterations, &mut key);
        Self(Aes256Gcm::new(&key.into()))
    }

    /// Zašifrovaná data v base64, na začátku `nonce`; `aad` se jen ověřuje.
    pub fn seal(&self, nonce: [u8; 12], aad: &[u8], data: &[u8]) -> Result<String, Error> {
        let sealed = self
            .0
            .encrypt(&Nonce::from(nonce), Payload { msg: data, aad })?;
        Ok(base64(&[nonce.as_slice(), &sealed].concat()))
    }
}

/// Base64 (RFC 4648).
pub fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
