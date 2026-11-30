use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{Error, Result};
use crate::model::VaultPayload;
use crate::vault::format::{CipherHeader, KdfHeader, KeyWrap, VaultEnvelope};
use crate::vault::{CIPHER_ALGORITHM, FORMAT_NAME, KDF_ALGORITHM};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct VaultKey([u8; KEY_LEN]);

impl VaultKey {
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    pub fn random() -> Self {
        use rand::RngCore;
        let mut bytes = [0u8; KEY_LEN];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        Self(bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != KEY_LEN {
            return Err(Error::InvalidVault("chave com tamanho inválido"));
        }
        let mut key = [0u8; KEY_LEN];
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }
}

impl std::fmt::Debug for VaultKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VaultKey(<redacted>)")
    }
}

pub fn derive_key(password: &str, kdf: &KdfHeader) -> Result<VaultKey> {
    kdf.validate()?;
    let salt = B64.decode(kdf.salt_b64.as_bytes())?;
    let params = Params::new(
        kdf.memory_kib,
        kdf.iterations,
        kdf.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| Error::KdfBounds)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; KEY_LEN];
    argon
        .hash_password_into(password.as_bytes(), &salt, &mut key)
        .map_err(|_| Error::KdfBounds)?;
    Ok(VaultKey(key))
}

fn aad(kdf: &KdfHeader) -> Vec<u8> {
    format!(
        "{FORMAT_NAME}:v1:{KDF_ALGORITHM}:m={},t={},p={}:salt={}:{CIPHER_ALGORITHM}",
        kdf.memory_kib, kdf.iterations, kdf.parallelism, kdf.salt_b64
    )
    .into_bytes()
}

pub fn seal(
    payload: &VaultPayload,
    key: &VaultKey,
    kdf: &KdfHeader,
    created_at: chrono::DateTime<chrono::Utc>,
) -> Result<VaultEnvelope> {
    seal_with_wrap(payload, key, kdf, created_at, None)
}

pub fn seal_with_wrap(
    payload: &VaultPayload,
    key: &VaultKey,
    kdf: &KdfHeader,
    created_at: chrono::DateTime<chrono::Utc>,
    key_wrap: Option<KeyWrap>,
) -> Result<VaultEnvelope> {
    kdf.validate()?;
    if let Some(wrap) = &key_wrap {
        wrap.validate()?;
    }
    let plaintext = serde_json::to_vec(payload)?;
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce_bytes = random_nonce();
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: &plaintext,
                aad: &aad(kdf),
            },
        )
        .map_err(|_| Error::Crypto)?;
    Ok(VaultEnvelope {
        format: FORMAT_NAME.to_owned(),
        version: 1,
        kdf: kdf.clone(),
        cipher: CipherHeader {
            algorithm: CIPHER_ALGORITHM.to_owned(),
            nonce_b64: B64.encode(nonce_bytes),
        },
        ciphertext_b64: B64.encode(ciphertext),
        created_at,
        updated_at: chrono::Utc::now(),
        key_wrap,
    })
}

pub fn open(envelope: &VaultEnvelope, password: &str) -> Result<VaultPayload> {
    let key = derive_key(password, &envelope.kdf)?;
    open_with_key(envelope, &key)
}

pub fn open_with_key(envelope: &VaultEnvelope, key: &VaultKey) -> Result<VaultPayload> {
    envelope.validate()?;
    let nonce_bytes = B64.decode(envelope.cipher.nonce_b64.as_bytes())?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err(Error::InvalidVault("nonce com tamanho inválido"));
    }
    let ciphertext = B64.decode(envelope.ciphertext_b64.as_bytes())?;
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XNonce::from_slice(&nonce_bytes);
    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &ciphertext,
                aad: &aad(&envelope.kdf),
            },
        )
        .map_err(|_| Error::Unlock)?;
    let payload: VaultPayload = serde_json::from_slice(&plaintext)?;
    if payload.version != crate::model::VAULT_FORMAT_VERSION {
        return Err(Error::UnsupportedVault(payload.version));
    }
    Ok(payload)
}

fn random_nonce() -> [u8; NONCE_LEN] {
    use rand::RngCore;
    let mut nonce = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    nonce
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::format::KdfHeader;

    fn fast_kdf() -> KdfHeader {
        KdfHeader {
            algorithm: KDF_ALGORITHM.to_owned(),
            memory_kib: 16 * 1024,
            iterations: 1,
            parallelism: 1,
            salt_b64: B64.encode([7u8; 16]),
        }
    }

    #[test]
    fn derive_is_deterministic_for_same_salt() {
        let k = fast_kdf();
        let a = derive_key("teste", &k).unwrap();
        let b = derive_key("teste", &k).unwrap();
        assert_eq!(a.as_bytes(), b.as_bytes());
    }

    #[test]
    fn wrong_password_fails() {
        let k = fast_kdf();
        let key = derive_key("correta", &k).unwrap();
        let env = seal(&VaultPayload::empty(), &key, &k, chrono::Utc::now()).unwrap();
        assert!(matches!(open(&env, "errada"), Err(Error::Unlock)));
    }

    #[test]
    fn tampered_header_fails() {
        let k = fast_kdf();
        let key = derive_key("correta", &k).unwrap();
        let mut env = seal(&VaultPayload::empty(), &key, &k, chrono::Utc::now()).unwrap();
        env.kdf.memory_kib = 32 * 1024;
        assert!(matches!(open(&env, "correta"), Err(Error::Unlock)));
    }

    #[test]
    fn out_of_bounds_kdf_is_rejected_before_hashing() {
        let k = fast_kdf();
        let key = derive_key("correta", &k).unwrap();
        let mut env = seal(&VaultPayload::empty(), &key, &k, chrono::Utc::now()).unwrap();
        env.kdf.memory_kib = 1024 * 1024;
        assert!(matches!(open(&env, "correta"), Err(Error::KdfBounds)));
    }
}
