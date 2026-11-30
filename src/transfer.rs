use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::model::{Account, Provenanced, Rank, SecretString, EXPORT_FORMAT_VERSION};

pub const EXPORT_FORMAT: &str = "riftvault-export";

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportEnvelope {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub includes_secrets: bool,
    pub accounts: Vec<ExportAccount>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportAccount {
    pub label: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default)]
    pub riot_id: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub solo: Option<Rank>,
    #[serde(default)]
    pub flex: Option<Rank>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ImportSummary {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

impl ExportEnvelope {
    pub fn from_accounts(accounts: &[Account], include_secrets: bool) -> Self {
        Self {
            format: EXPORT_FORMAT.to_owned(),
            version: EXPORT_FORMAT_VERSION,
            exported_at: Utc::now(),
            includes_secrets: include_secrets,
            accounts: accounts
                .iter()
                .map(|a| ExportAccount {
                    label: a.label.clone(),
                    email: a.email.clone(),
                    password: include_secrets.then(|| a.password.expose().to_owned()),
                    riot_id: a.riot_id.as_ref().map(|p| p.value.clone()),
                    server: a.server.as_ref().map(|p| p.value.clone()),
                    level: a.level.as_ref().map(|p| p.value),
                    solo: a.solo.as_ref().map(|p| p.value.clone()),
                    flex: a.flex.as_ref().map(|p| p.value.clone()),
                    notes: a.notes.clone(),
                    tags: a.tags.clone(),
                    last_login_at: a.last_login_at,
                })
                .collect(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.format != EXPORT_FORMAT {
            return Err(Error::Import("formato de export desconhecido"));
        }
        if self.version != EXPORT_FORMAT_VERSION {
            return Err(Error::Import("versão de export incompatível"));
        }
        for account in &self.accounts {
            if account.email.trim().is_empty() || account.label.trim().is_empty() {
                return Err(Error::Import("conta sem rótulo ou usuário"));
            }
        }
        Ok(())
    }

    pub fn accounts(self) -> Vec<Account> {
        self.accounts
            .into_iter()
            .map(ExportAccount::into_account)
            .collect()
    }
}

impl ExportAccount {
    fn into_account(self) -> Account {
        let password = self.password.unwrap_or_default();
        let mut account = Account::new(self.email, SecretString::new(password), self.label);
        account.riot_id = self.riot_id.map(Provenanced::import);
        account.server = self.server.map(Provenanced::import);
        account.level = self.level.map(Provenanced::import);
        account.solo = self.solo.map(Provenanced::import);
        account.flex = self.flex.map(Provenanced::import);
        account.notes = self.notes;
        account.tags = self.tags;
        account.last_login_at = self.last_login_at;
        account
    }
}

pub fn to_json(accounts: &[Account], include_secrets: bool) -> Result<String> {
    let envelope = ExportEnvelope::from_accounts(accounts, include_secrets);
    serde_json::to_string_pretty(&envelope).map_err(Error::from)
}

pub fn from_json(text: &str) -> Result<Vec<Account>> {
    let envelope: ExportEnvelope = serde_json::from_str(text)?;
    envelope.validate()?;
    Ok(envelope.accounts())
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct CsvRow {
    label: String,
    email: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    riot_id: String,
    #[serde(default)]
    server: String,
    #[serde(default)]
    level: String,
    #[serde(default)]
    solo_tier: String,
    #[serde(default)]
    solo_division: String,
    #[serde(default)]
    solo_lp: String,
    #[serde(default)]
    solo_wins: String,
    #[serde(default)]
    solo_losses: String,
    #[serde(default)]
    solo_provisional: String,
    #[serde(default)]
    flex_tier: String,
    #[serde(default)]
    flex_division: String,
    #[serde(default)]
    flex_lp: String,
    #[serde(default)]
    flex_wins: String,
    #[serde(default)]
    flex_losses: String,
    #[serde(default)]
    flex_provisional: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    tags: String,
}

pub fn to_csv(accounts: &[Account], include_secrets: bool) -> Result<String> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    for a in accounts {
        let row = CsvRow {
            label: guard(&a.label),
            email: guard(&a.email),
            password: if include_secrets {
                guard(a.password.expose())
            } else {
                String::new()
            },
            riot_id: a
                .riot_id
                .as_ref()
                .map(|p| guard(&p.value))
                .unwrap_or_default(),
            server: a
                .server
                .as_ref()
                .map(|p| guard(&p.value))
                .unwrap_or_default(),
            level: a
                .level
                .as_ref()
                .map(|p| p.value.to_string())
                .unwrap_or_default(),
            solo_tier: a
                .solo
                .as_ref()
                .map(|p| guard(&p.value.tier))
                .unwrap_or_default(),
            solo_division: a
                .solo
                .as_ref()
                .map(|p| guard(&p.value.division))
                .unwrap_or_default(),
            solo_lp: a
                .solo
                .as_ref()
                .map(|p| p.value.lp.to_string())
                .unwrap_or_default(),
            solo_wins: a
                .solo
                .as_ref()
                .map(|p| p.value.wins.to_string())
                .unwrap_or_default(),
            solo_losses: a
                .solo
                .as_ref()
                .map(|p| p.value.losses.to_string())
                .unwrap_or_default(),
            solo_provisional: a
                .solo
                .as_ref()
                .map(|p| p.value.provisional.to_string())
                .unwrap_or_default(),
            flex_tier: a
                .flex
                .as_ref()
                .map(|p| guard(&p.value.tier))
                .unwrap_or_default(),
            flex_division: a
                .flex
                .as_ref()
                .map(|p| guard(&p.value.division))
                .unwrap_or_default(),
            flex_lp: a
                .flex
                .as_ref()
                .map(|p| p.value.lp.to_string())
                .unwrap_or_default(),
            flex_wins: a
                .flex
                .as_ref()
                .map(|p| p.value.wins.to_string())
                .unwrap_or_default(),
            flex_losses: a
                .flex
                .as_ref()
                .map(|p| p.value.losses.to_string())
                .unwrap_or_default(),
            flex_provisional: a
                .flex
                .as_ref()
                .map(|p| p.value.provisional.to_string())
                .unwrap_or_default(),
            notes: guard(&a.notes),
            tags: guard(&a.tags.join(";")),
        };
        writer.serialize(row).map_err(|_| Error::ExportRefused)?;
    }
    let bytes = writer.into_inner().map_err(|_| Error::ExportRefused)?;
    String::from_utf8(bytes).map_err(|_| Error::ExportRefused)
}

pub fn from_csv(text: &str) -> Result<Vec<Account>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut out = Vec::new();
    for row in reader.deserialize::<CsvRow>() {
        let row = row.map_err(|_| Error::Import("linha CSV inválida"))?;
        if row.email.trim().is_empty() {
            continue;
        }
        let mut account = Account::new(
            unguard(&row.email),
            SecretString::new(unguard(&row.password)),
            if row.label.trim().is_empty() {
                unguard(&row.email)
            } else {
                unguard(&row.label)
            },
        );
        if !row.riot_id.trim().is_empty() {
            account.riot_id = Some(Provenanced::import(unguard(&row.riot_id)));
        }
        if !row.server.trim().is_empty() {
            account.server = Some(Provenanced::import(unguard(&row.server)));
        }
        if let Ok(level) = row.level.trim().parse::<u32>() {
            account.level = Some(Provenanced::import(level));
        }
        account.solo = parse_rank(
            "RANKED_SOLO_5x5",
            &row.solo_tier,
            &row.solo_division,
            &row.solo_lp,
            &row.solo_wins,
            &row.solo_losses,
            &row.solo_provisional,
        );
        account.flex = parse_rank(
            "RANKED_FLEX_SR",
            &row.flex_tier,
            &row.flex_division,
            &row.flex_lp,
            &row.flex_wins,
            &row.flex_losses,
            &row.flex_provisional,
        );
        account.notes = unguard(&row.notes);
        account.tags = row
            .tags
            .split(';')
            .map(unguard)
            .filter(|s| !s.is_empty())
            .collect();
        out.push(account);
    }
    Ok(out)
}

fn parse_rank(
    queue: &str,
    tier: &str,
    division: &str,
    lp: &str,
    wins: &str,
    losses: &str,
    provisional: &str,
) -> Option<Provenanced<Rank>> {
    if tier.trim().is_empty() {
        return None;
    }
    Some(Provenanced::import(Rank {
        queue: queue.to_owned(),
        tier: unguard(tier),
        division: unguard(division),
        lp: lp.trim().parse().unwrap_or(0),
        wins: wins.trim().parse().unwrap_or(0),
        losses: losses.trim().parse().unwrap_or(0),
        provisional: provisional.trim().eq_ignore_ascii_case("true"),
    }))
}

fn guard(value: &str) -> String {
    if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

fn unguard(value: &str) -> String {
    let mut chars = value.chars();
    if chars.next() == Some('\'') {
        let rest = chars.as_str();
        if rest.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            return rest.to_owned();
        }
    }
    value.to_owned()
}

pub fn write_export(path: &Path, text: &str) -> Result<()> {
    crate::vault::storage::write_atomic(path, text.as_bytes())?;
    crate::platform::restrict_file(path)?;
    Ok(())
}

pub fn merge_into(
    existing: &mut Vec<Account>,
    incoming: Vec<Account>,
    replace: bool,
) -> Result<ImportSummary> {
    if replace {
        existing.clear();
    }
    let mut summary = ImportSummary::default();
    for mut candidate in incoming {
        if candidate.email.trim().is_empty() || candidate.label.trim().is_empty() {
            summary.skipped += 1;
            continue;
        }
        if let Some(current) = existing
            .iter_mut()
            .find(|a| a.email.eq_ignore_ascii_case(&candidate.email))
        {
            if candidate.password.is_empty() {
                candidate.password = current.password.clone();
            }
            candidate.id = current.id;
            candidate.created_at = current.created_at;
            candidate.puuid_hash = current.puuid_hash.clone();
            *current = candidate;
            summary.updated += 1;
        } else {
            existing.push(candidate);
            summary.added += 1;
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn account() -> Account {
        let mut a = Account::new(
            "teste@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Teste".to_owned(),
        );
        a.riot_id = Some(Provenanced::manual("Teste#BR1".to_owned()));
        a.level = Some(Provenanced::manual(94));
        a.notes = "=HYPERLINK(\"x\")".to_owned();
        a
    }

    #[test]
    fn json_roundtrip_with_secrets() {
        let a = account();
        let text = to_json(&[a], true).unwrap();
        let back = from_json(&text).unwrap();
        assert_eq!(back[0].email, "teste@example.invalid");
        assert_eq!(back[0].password.expose(), "segredo");
        assert_eq!(back[0].riot_id.as_ref().unwrap().value, "Teste#BR1");
    }

    #[test]
    fn json_without_secrets_has_no_password() {
        let text = to_json(&[account()], false).unwrap();
        assert!(!text.contains("segredo"));
        let back = from_json(&text).unwrap();
        assert!(back[0].password.is_empty());
    }

    #[test]
    fn csv_guards_formula_injection() {
        let text = to_csv(&[account()], true).unwrap();
        assert!(text.contains("\'=HYPERLINK"));
        let back = from_csv(&text).unwrap();
        assert_eq!(back[0].notes, "=HYPERLINK(\"x\")");
    }

    proptest! {
        #[test]
        fn json_roundtrip_is_lossless(
            label in "[A-Za-z0-9][A-Za-z0-9 ]{0,39}",
            email in "[a-z]{3,10}@[a-z]{3,8}\\.invalid",
            password in "[A-Za-z0-9!@#]{8,40}",
            riot_id in "[A-Za-z0-9]{1,12}#[A-Z]{2,3}[0-9]",
        ) {
            let mut a = Account::new(email.clone(), SecretString::from(password.clone()), label.clone());
            a.riot_id = Some(Provenanced::manual(riot_id.clone()));
            let text = to_json(&[a], true).unwrap();
            let back = from_json(&text).unwrap();
            prop_assert_eq!(&back[0].label, &label);
            prop_assert_eq!(&back[0].email, &email);
            prop_assert_eq!(back[0].password.expose(), &password);
            prop_assert_eq!(&back[0].riot_id.as_ref().unwrap().value, &riot_id);
        }
    }

    #[test]
    fn merge_preserves_password_when_export_omits_it() {
        let mut existing = vec![account()];
        let mut candidate = account();
        candidate.password = SecretString::from("");
        candidate.label = "Novo".to_owned();
        let summary = merge_into(&mut existing, vec![candidate], false).unwrap();
        assert_eq!(summary.updated, 1);
        assert_eq!(existing[0].label, "Novo");
        assert_eq!(existing[0].password.expose(), "segredo");
    }
}
