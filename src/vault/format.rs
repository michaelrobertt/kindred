use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const SALT_LEN: usize = 16;
pub const MIN_MEMORY_KIB: u32 = 16 * 1024;
pub const MAX_MEMORY_KIB: u32 = 256 * 1024;
pub const MIN_ITERATIONS: u32 = 1;
pub const MAX_ITERATIONS: u32 = 10;
pub const MIN_PARALLELISM: u32 = 1;
pub const MAX_PARALLELISM: u32 = 4;

// Parâmetros iniciais; serão calibrados com benchmark no hardware alvo antes do release.
pub const DEFAULT_MEMORY_KIB: u32 = 64 * 1024;
pub const DEFAULT_ITERATIONS: u32 = 3;
pub const DEFAULT_PARALLELISM: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KdfHeader {
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub salt_b64: String,
}

impl KdfHeader {
    pub fn new_default() -> Self {
        use rand::RngCore;
        let mut salt = [0u8; SALT_LEN];
        rand::rngs::OsRng.fill_bytes(&mut salt);
        Self {
            algorithm: super::KDF_ALGORITHM.to_owned(),
            memory_kib: DEFAULT_MEMORY_KIB,
            iterations: DEFAULT_ITERATIONS,
            parallelism: DEFAULT_PARALLELISM,
            salt_b64: B64.encode(salt),
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.algorithm != super::KDF_ALGORITHM {
            return Err(Error::InvalidVault("KDF desconhecido"));
        }
        if !(MIN_MEMORY_KIB..=MAX_MEMORY_KIB).contains(&self.memory_kib)
            || !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&self.iterations)
            || !(MIN_PARALLELISM..=MAX_PARALLELISM).contains(&self.parallelism)
        {
            return Err(Error::KdfBounds);
        }
        let salt = B64.decode(self.salt_b64.as_bytes())?;
        if salt.len() != SALT_LEN {
            return Err(Error::InvalidVault("salt com tamanho inválido"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CipherHeader {
    pub algorithm: String,
    pub nonce_b64: String,
}

pub const DEVICE_KEY_ALGORITHM: &str = "dpapi-current-user";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyWrap {
    pub algorithm: String,
    pub blob_b64: String,
}

impl KeyWrap {
    pub fn validate(&self) -> Result<()> {
        if self.algorithm != DEVICE_KEY_ALGORITHM {
            return Err(Error::InvalidVault("proteção de chave desconhecida"));
        }
        let blob = B64.decode(self.blob_b64.as_bytes())?;
        if blob.is_empty() {
            return Err(Error::InvalidVault("chave de dispositivo vazia"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaultEnvelope {
    pub format: String,
    pub version: u32,
    pub kdf: KdfHeader,
    pub cipher: CipherHeader,
    pub ciphertext_b64: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Presente quando a chave aleatória é protegida pelo DPAPI do usuário
    /// Windows, em vez de derivada de uma senha mestra.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_wrap: Option<KeyWrap>,
}

impl VaultEnvelope {
    pub fn validate(&self) -> Result<()> {
        if self.format != super::FORMAT_NAME {
            return Err(Error::InvalidVault("formato desconhecido"));
        }
        if self.version != 1 {
            return Err(Error::UnsupportedVault(self.version));
        }
        if self.cipher.algorithm != super::CIPHER_ALGORITHM {
            return Err(Error::InvalidVault("cifra desconhecida"));
        }
        self.kdf.validate()?;
        if let Some(wrap) = &self.key_wrap {
            wrap.validate()?;
        }
        Ok(())
    }
}
