pub mod crypto;
pub mod format;
pub mod session;
pub mod storage;

pub use crypto::VaultKey;
pub use format::{
    CipherHeader, KdfHeader, VaultEnvelope, DEFAULT_ITERATIONS, DEFAULT_MEMORY_KIB,
    DEFAULT_PARALLELISM, MAX_ITERATIONS, MAX_MEMORY_KIB, MAX_PARALLELISM, MIN_ITERATIONS,
    MIN_MEMORY_KIB, MIN_PARALLELISM, SALT_LEN,
};
pub use session::VaultSession;
pub use storage::{UnlockedVault, Vault};

pub const FORMAT_NAME: &str = "riftvault";
pub const KDF_ALGORITHM: &str = "argon2id";
pub const CIPHER_ALGORITHM: &str = "xchacha20poly1305";
