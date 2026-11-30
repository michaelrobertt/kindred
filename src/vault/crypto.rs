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

    /// Vetor gerado fora do RiftVault com argon2-cffi 25.1.0 (bindings
    /// para a implementação de referência do Argon2), em 2026-11-30:
    /// Argon2id v19, senha "riftvault-cross-check", salt 00..0f,
    /// m=16384 KiB, t=1, p=1, saída de 32 bytes. Confirma que a KDF do
    /// cofre não é apenas auto-consistente.
    #[test]
    fn argon2id_matches_reference_implementation() {
        let kdf = KdfHeader {
            algorithm: KDF_ALGORITHM.to_owned(),
            memory_kib: 16 * 1024,
            iterations: 1,
            parallelism: 1,
            salt_b64: B64.encode((0u8..16).collect::<Vec<_>>()),
        };
        let key = derive_key("riftvault-cross-check", &kdf).unwrap();
        assert_eq!(
            hex::encode(key.as_bytes()),
            "2c9ac0f41fbc6b5110712451139b54163fd164f688420472640e1727362abe25"
        );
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

    /// Vetor independente do Apêndice A.3.1 de
    /// draft-irtf-cfrg-xchacha-03 (IETF, janeiro de 2020). Se este teste
    /// passar, o encapsulamento AEAD do RiftVault usa o XChaCha20-Poly1305
    /// padronizado, não apenas uma rotina de ida e volta própria.
    #[test]
    fn xchacha20_poly1305_matches_ietf_known_answer() {
        let key = hex::decode(
            "808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f",
        )
        .unwrap();
        let nonce = hex::decode("404142434445464748494a4b4c4d4e4f5051525354555657").unwrap();
        let aad = hex::decode("50515253c0c1c2c3c4c5c6c7").unwrap();
        let plaintext = hex::decode("4c616469657320616e642047656e746c656d656e206f662074686520636c617373206f66202739393a204966204920636f756c64206f6666657220796f75206f6e6c79206f6e652074697020666f7220746865206675747572652c2073756e73637265656e20776f756c642062652069742e").unwrap();
        let expected = "bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b4522f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff921f9664c97637da9768812f615c68b13b52ec0875924c1c7987947deafd8780acf49";
        let cipher = XChaCha20Poly1305::new_from_slice(&key).unwrap();
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &plaintext,
                    aad: &aad,
                },
            )
            .unwrap();
        assert_eq!(hex::encode(&ciphertext), expected);
        let opened = cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: &aad,
                },
            )
            .unwrap();
        assert_eq!(opened, plaintext);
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
