//! Utilitários de segredos mantidos fora do modelo persistido.

use zeroize::Zeroizing;

/// Executa uma função com um buffer que é limpo ao sair, mesmo em erro.
pub fn with_secret_bytes<R>(bytes: Vec<u8>, f: impl FnOnce(&[u8]) -> R) -> R {
    let bytes = Zeroizing::new(bytes);
    f(&bytes)
}
