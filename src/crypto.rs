use anyhow::{Result, anyhow};
use argon2::Argon2;
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Key, Nonce,
};
use rand::RngCore;
use zeroize::Zeroize;

const MAGIC: &[u8] = b"PASS_VAULT_V1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let argon2 = Argon2::default();
    let mut key = [0u8; 32];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow!("Failed to derive key: {e}"))?;
    Ok(key)
}

pub(crate) fn encrypt_bytes(password: &str, plaintext: &[u8]) -> Result<Vec<u8>> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    let mut rng = rand::rng();
    rng.fill_bytes(&mut salt);
    rng.fill_bytes(&mut nonce_bytes);

    let key_bytes = derive_key(password, &salt)?;
    let key = Key::from_slice(&key_bytes);
    let cipher = ChaCha20Poly1305::new(key);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| anyhow!("Encryption failed: {e}"))?;

    // Format: MAGIC | salt | nonce | ciphertext
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);

    // best effort: wipe key bytes
    let mut key_bytes_owned = key_bytes;
    key_bytes_owned.zeroize();

    Ok(out)
}

pub(crate) fn decrypt_bytes(password: &str, data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < MAGIC.len() + SALT_LEN + NONCE_LEN {
        anyhow::bail!("Vault data too short or corrupted");
    }

    let (magic, rest) = data.split_at(MAGIC.len());
    if magic != MAGIC {
        anyhow::bail!("Invalid vault header (wrong file or not encrypted)");
    }

    let (salt, rest) = rest.split_at(SALT_LEN);
    let (nonce_bytes, ciphertext) = rest.split_at(NONCE_LEN);

    let key_bytes = derive_key(password, salt)?;
    let key = Key::from_slice(&key_bytes);
    let cipher = ChaCha20Poly1305::new(key);
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| anyhow!("Decryption failed (wrong password?): {e}"))?;

    let mut key_bytes_owned = key_bytes;
    key_bytes_owned.zeroize();

    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::{decrypt_bytes, encrypt_bytes};

    #[test]
    fn round_trip_encrypt_decrypt() {
        let password = "secret";
        let plaintext = b"hello world";

        let encrypted = encrypt_bytes(password, plaintext).expect("encrypt");
        let decrypted = decrypt_bytes(password, &encrypted).expect("decrypt");

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn decrypt_fails_with_wrong_password() {
        let plaintext = b"hello world";
        let encrypted = encrypt_bytes("right-pass", plaintext).expect("encrypt");

        let result = decrypt_bytes("wrong-pass", &encrypted);
        assert!(result.is_err(), "expected decryption to fail with wrong password");
    }
}
