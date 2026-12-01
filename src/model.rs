use std::fmt;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const VAULT_FORMAT_VERSION: u32 = 1;
pub const EXPORT_FORMAT_VERSION: u32 = 1;

/// String secreta com `Debug` redigido e limpeza de memória no drop.
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString(<redacted>)")
    }
}

impl From<&'static str> for SecretString {
    fn from(value: &'static str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataSource {
    Lcu,
    Manual,
    Import,
    Unknown,
}

impl fmt::Display for DataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lcu => f.write_str("LCU local"),
            Self::Manual => f.write_str("manual"),
            Self::Import => f.write_str("importação"),
            Self::Unknown => f.write_str("desconhecido"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Medium,
    Low,
    Unknown,
}

impl fmt::Display for Confidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::High => f.write_str("alta"),
            Self::Medium => f.write_str("média"),
            Self::Low => f.write_str("baixa"),
            Self::Unknown => f.write_str("desconhecida"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenanced<T> {
    pub value: T,
    pub source: DataSource,
    pub captured_at: DateTime<Utc>,
    pub client_version: Option<String>,
    pub confidence: Confidence,
}

impl<T> Provenanced<T> {
    pub fn lcu(value: T, client_version: Option<String>) -> Self {
        Self {
            value,
            source: DataSource::Lcu,
            captured_at: Utc::now(),
            client_version,
            confidence: Confidence::High,
        }
    }

    pub fn manual(value: T) -> Self {
        Self {
            value,
            source: DataSource::Manual,
            captured_at: Utc::now(),
            client_version: None,
            confidence: Confidence::High,
        }
    }

    pub fn import(value: T) -> Self {
        Self {
            value,
            source: DataSource::Import,
            captured_at: Utc::now(),
            client_version: None,
            confidence: Confidence::Low,
        }
    }

    pub fn is_stale(&self, max_age: Duration, current_version: Option<&str>) -> bool {
        let old = Utc::now().signed_duration_since(self.captured_at) > max_age;
        let version_changed = match (current_version, self.client_version.as_deref()) {
            (Some(now), Some(then)) => now != then,
            _ => false,
        };
        old || version_changed
    }

    pub fn age_label(&self) -> String {
        let secs = Utc::now()
            .signed_duration_since(self.captured_at)
            .num_seconds()
            .max(0);
        if secs < 60 {
            format!("há {secs}s")
        } else if secs < 3600 {
            format!("há {}min", secs / 60)
        } else if secs < 86_400 {
            format!("há {}h", secs / 3600)
        } else {
            format!("há {}d", secs / 86_400)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rank {
    pub queue: String,
    pub tier: String,
    pub division: String,
    pub lp: u32,
    pub wins: u32,
    pub losses: u32,
    pub provisional: bool,
}

impl Rank {
    pub fn display(&self) -> String {
        if self.tier.is_empty() || self.tier == "NA" {
            return "Sem classificação".to_owned();
        }
        let div = if self.division.is_empty() || self.division == "NA" {
            String::new()
        } else {
            format!(" {}", self.division)
        };
        let prov = if self.provisional {
            " (provisório)"
        } else {
            ""
        };
        format!(
            "{}{} · {} LP · {}V/{}D{}",
            self.tier, div, self.lp, self.wins, self.losses, prov
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub label: String,
    pub email: String,
    pub password: SecretString,
    #[serde(default)]
    pub riot_id: Option<Provenanced<String>>,
    #[serde(default)]
    pub server: Option<Provenanced<String>>,
    #[serde(default)]
    pub level: Option<Provenanced<u32>>,
    /// Ícone de invocador capturado no último sync, como data URL.
    /// Guardar o bitmap evita buscar imagens de perfil fora deste computador.
    #[serde(default)]
    pub profile_icon_id: Option<Provenanced<u32>>,
    #[serde(default)]
    pub profile_icon_data: Option<String>,
    #[serde(default)]
    pub solo: Option<Provenanced<Rank>>,
    #[serde(default)]
    pub flex: Option<Provenanced<Rank>>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub last_login_at: Option<DateTime<Utc>>,
    /// SHA-256 do PUUID da LCU; nunca o PUUID bruto. Usado para impedir sync cruzado.
    #[serde(default)]
    pub puuid_hash: Option<String>,
    #[serde(default)]
    pub last_sync_at: Option<DateTime<Utc>>,
}

impl Account {
    pub fn new(email: String, password: SecretString, label: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            label,
            email,
            password,
            riot_id: None,
            server: None,
            level: None,
            profile_icon_id: None,
            profile_icon_data: None,
            solo: None,
            flex: None,
            notes: String::new(),
            tags: Vec::new(),
            created_at: now,
            updated_at: now,
            last_login_at: None,
            puuid_hash: None,
            last_sync_at: None,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = Utc::now();
    }

    pub fn display_name(&self) -> &str {
        if self.label.trim().is_empty() {
            &self.email
        } else {
            &self.label
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub auto_lock_minutes: u64,
    pub clipboard_clear_seconds: u64,
    pub lcu_poll_seconds: u64,
    pub confirm_before_login: bool,
    pub allow_clipboard_fallback: bool,
    pub remember_device: bool,
    #[serde(default)]
    pub auto_accept_ready_check: bool,
    #[serde(default)]
    pub auto_honor: bool,
    #[serde(default)]
    pub auto_requeue: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 10,
            clipboard_clear_seconds: 30,
            lcu_poll_seconds: 30,
            confirm_before_login: true,
            allow_clipboard_fallback: false,
            remember_device: false,
            auto_accept_ready_check: false,
            auto_honor: false,
            auto_requeue: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultPayload {
    pub version: u32,
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub settings: Settings,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl VaultPayload {
    pub fn empty() -> Self {
        let now = Utc::now();
        Self {
            version: VAULT_FORMAT_VERSION,
            accounts: Vec::new(),
            settings: Settings::default(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn find(&self, id: Uuid) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn find_mut(&mut self, id: Uuid) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn find_email(&self, email: &str) -> Option<&Account> {
        let email = email.trim().to_lowercase();
        self.accounts
            .iter()
            .find(|a| a.email.to_lowercase() == email)
    }
}
