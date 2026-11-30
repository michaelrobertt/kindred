use thiserror::Error;

/// Erros do produto. Nenhuma variante carrega senha, token, ciphertext ou corpo de resposta da LCU.
#[derive(Debug, Error)]
pub enum Error {
    #[error("falha de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON inválido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("formato dos dados locais inválido: {0}")]
    InvalidVault(&'static str),
    #[error("senha mestra incorreta ou dados locais corrompidos")]
    Unlock,
    #[error("versão dos dados locais não suportada: {0}")]
    UnsupportedVault(u32),
    #[error("parâmetros de KDF fora dos limites de segurança")]
    KdfBounds,
    #[error("falha criptográfica")]
    Crypto,
    #[error("base64 inválido")]
    Base64(#[from] base64::DecodeError),
    #[error("LCU indisponível: {0}")]
    Lcu(&'static str),
    #[error("LCU indisponível: {0}")]
    LcuDetail(String),
    #[error("HTTP da LCU falhou: {0}")]
    LcuHttp(String),
    #[error("LCU não respondeu dentro do prazo")]
    LcuTimeout,
    #[error("lockfile inválido")]
    Lockfile,
    #[error("lockfile stale: o PID não está mais em execução")]
    StaleLockfile,
    #[error("conta não encontrada")]
    AccountNotFound,
    #[error("operação cancelada")]
    Cancelled,
    #[error("plataforma não suportada")]
    UnsupportedPlatform,
    #[error("automação indisponível: {0}")]
    Automation(&'static str),
    #[error("automação indisponível: {0}")]
    AutomationDetail(String),
    #[error("importação inválida: {0}")]
    Import(&'static str),
    #[error("exportação recusada: confirmação explícita necessária")]
    ExportRefused,
    #[error("operação recusada: confirmação explícita necessária")]
    ConfirmationRequired,
    #[error("operação inválida: {0}")]
    Invalid(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;
