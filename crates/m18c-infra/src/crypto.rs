//! Signing and response decryption for the jmcomic API.

use aes::Aes256;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, KeyInit};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use md5::{Digest, Md5};

use crate::JmError;

/// Lowercase hex MD5 of the input.
#[must_use]
pub fn md5_hex(data: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(data.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Request token: `md5(timestamp + secret)`.
#[must_use]
pub fn sign(ts: u64, secret: &str) -> String {
    md5_hex(&format!("{ts}{secret}"))
}

/// Decrypt the `data` field of a `JmResp`.
///
/// The protocol uses AES-256-ECB with a key derived from the request
/// timestamp, then PKCS#7 padding.
pub fn decrypt_data(ts: u64, data: &str, secret: &str) -> Result<String, JmError> {
    let encrypted = STANDARD
        .decode(data)
        .map_err(|err| JmError::Crypto(format!("base64 decode failed: {err}")))?;

    if encrypted.is_empty() || encrypted.len() % 16 != 0 {
        return Err(JmError::Crypto(format!(
            "invalid ciphertext length: {}",
            encrypted.len()
        )));
    }

    let key = md5_hex(&format!("{ts}{secret}"));
    let cipher = Aes256::new(GenericArray::from_slice(key.as_bytes()));

    let mut plaintext = Vec::with_capacity(encrypted.len());
    for chunk in encrypted.chunks(16) {
        let mut block = GenericArray::clone_from_slice(chunk);
        cipher.decrypt_block(&mut block);
        plaintext.extend_from_slice(&block);
    }

    let padding = *plaintext
        .last()
        .ok_or_else(|| JmError::Crypto("empty plaintext".to_owned()))? as usize;
    if padding == 0 || padding > 16 || padding > plaintext.len() {
        return Err(JmError::Crypto(format!(
            "invalid PKCS#7 padding: {padding}"
        )));
    }
    plaintext.truncate(plaintext.len() - padding);

    String::from_utf8(plaintext).map_err(|err| JmError::Crypto(format!("invalid UTF-8: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_known_vector() {
        assert_eq!(
            sign(1_700_000_000, "18comicAPP"),
            "1c6fa345eea2e10d5a30880ec2a7e0b3"
        );
    }

    #[test]
    fn decrypt_rejects_bad_base64() {
        assert!(decrypt_data(1, "not-base64!!!", "secret").is_err());
    }

    #[test]
    fn decrypt_rejects_bad_length() {
        assert!(decrypt_data(1, "AAAA", "secret").is_err());
    }
}
