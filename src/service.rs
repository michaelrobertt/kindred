use std::path::Path;
use std::process::Command;

use uuid::Uuid;

use crate::error::{Error, Result};
use crate::lcu::sync::{apply_snapshot, detect_league, fetch_snapshot, SyncReport};
use crate::model::{Account, Provenanced, SecretString, Settings};
use crate::paths;
use crate::transfer::{self, ImportSummary};
use crate::vault::session::VaultSession;

pub fn find_account<'a>(accounts: &'a [Account], selector: &str) -> Result<&'a Account> {
    let idx = find_index(accounts, selector)?;
    Ok(&accounts[idx])
}

pub fn find_account_mut<'a>(
    accounts: &'a mut [Account],
    selector: &str,
) -> Result<&'a mut Account> {
    let idx = find_index(accounts, selector)?;
    Ok(&mut accounts[idx])
}

fn find_index(accounts: &[Account], selector: &str) -> Result<usize> {
    let selector = selector.trim();
    if selector.is_empty() {
        return Err(Error::AccountNotFound);
    }
    if let Ok(id) = Uuid::parse_str(selector) {
        if let Some(idx) = accounts.iter().position(|a| a.id == id) {
            return Ok(idx);
        }
    }
    if let Some(idx) = accounts
        .iter()
        .position(|a| a.email.eq_ignore_ascii_case(selector))
    {
        return Ok(idx);
    }
    let matches: Vec<usize> = accounts
        .iter()
        .enumerate()
        .filter(|(_, a)| a.label.eq_ignore_ascii_case(selector))
        .map(|(i, _)| i)
        .collect();
    match matches.as_slice() {
        [idx] => Ok(*idx),
        [] => Err(Error::AccountNotFound),
        _ => Err(Error::Invalid("seletor ambíguo; use o ID da conta")),
    }
}

pub fn add_account(
    session: &mut VaultSession,
    label: &str,
    email: &str,
    password: &str,
) -> Result<Uuid> {
    let label = label.trim();
    let email = email.trim();
    if !valid_login(email) {
        return Err(Error::Invalid("usuário Riot inválido"));
    }
    if password.is_empty() {
        return Err(Error::Invalid("senha vazia"));
    }
    if session
        .accounts()?
        .iter()
        .any(|a| a.email.eq_ignore_ascii_case(email))
    {
        return Err(Error::Invalid("já existe uma conta com este usuário"));
    }
    let account = Account::new(
        email.to_owned(),
        SecretString::new(password.to_owned()),
        label.to_owned(),
    );
    let id = account.id;
    session.mutate(|p| p.accounts.push(account))?;
    session.save()?;
    Ok(id)
}

pub fn update_account(
    session: &mut VaultSession,
    selector: &str,
    label: Option<&str>,
    email: Option<&str>,
    server: Option<&str>,
    notes: Option<&str>,
    tags: Option<&[String]>,
) -> Result<()> {
    let idx = find_index(session.accounts()?, selector)?;
    let new_email = email.map(str::trim).filter(|value| !value.is_empty());
    if let Some(value) = new_email {
        if !valid_login(value) {
            return Err(Error::Invalid("usuário Riot inválido"));
        }
        if session
            .accounts()?
            .iter()
            .enumerate()
            .any(|(index, account)| index != idx && account.email.eq_ignore_ascii_case(value))
        {
            return Err(Error::Invalid("já existe uma conta com este usuário"));
        }
    }
    let label = label.map(str::trim).filter(|value| !value.is_empty());
    if label.is_none()
        && new_email.is_none()
        && server.is_none()
        && notes.is_none()
        && tags.is_none()
    {
        return Err(Error::Invalid("nada para atualizar"));
    }
    session.mutate(|payload| {
        let account = &mut payload.accounts[idx];
        if let Some(value) = label {
            account.label = value.to_owned();
        }
        if let Some(value) = new_email {
            account.email = value.to_owned();
        }
        if let Some(value) = server {
            account.server = if value.trim().is_empty() {
                None
            } else {
                Some(Provenanced::manual(value.trim().to_owned()))
            };
        }
        if let Some(value) = notes {
            account.notes = value.to_owned();
        }
        if let Some(value) = tags {
            account.tags = value
                .iter()
                .map(|tag| tag.trim().to_owned())
                .filter(|tag| !tag.is_empty())
                .collect();
        }
        account.touch();
    })?;
    session.save()?;
    Ok(())
}

pub fn remove_account(session: &mut VaultSession, selector: &str) -> Result<()> {
    let idx = find_index(session.accounts()?, selector)?;
    session.mutate(|p| {
        p.accounts.remove(idx);
    })?;
    session.save()?;
    Ok(())
}

pub fn set_password(session: &mut VaultSession, selector: &str, new_password: &str) -> Result<()> {
    if new_password.is_empty() {
        return Err(Error::Invalid("senha vazia"));
    }
    let idx = find_index(session.accounts()?, selector)?;
    session.mutate(|p| {
        p.accounts[idx].password = SecretString::new(new_password.to_owned());
        p.accounts[idx].touch();
    })?;
    session.save()?;
    Ok(())
}

pub fn sync_account(session: &mut VaultSession, selector: &str, bind: bool) -> Result<SyncReport> {
    let (_, client) = detect_league(std::time::Duration::from_secs(8))?;
    let snapshot = fetch_snapshot(&client)?;
    let idx = find_index(session.accounts()?, selector)?;
    let report = session.mutate(|p| apply_snapshot(&mut p.accounts[idx], &snapshot, bind))??;
    session.save()?;
    Ok(report)
}

pub fn update_settings(session: &mut VaultSession, settings: Settings) -> Result<()> {
    session.mutate(|p| p.settings = settings)?;
    session.save()?;
    Ok(())
}

pub fn import_file(
    session: &mut VaultSession,
    path: &Path,
    csv: bool,
    replace: bool,
) -> Result<ImportSummary> {
    let text = std::fs::read_to_string(path)?;
    let incoming = if csv {
        transfer::from_csv(&text)?
    } else {
        transfer::from_json(&text)?
    };
    let summary =
        session.mutate(|p| transfer::merge_into(&mut p.accounts, incoming, replace))??;
    session.save()?;
    Ok(summary)
}

pub fn export_file(
    session: &VaultSession,
    path: &Path,
    csv: bool,
    include_secrets: bool,
) -> Result<()> {
    let text = if csv {
        transfer::to_csv(session.accounts()?, include_secrets)?
    } else {
        transfer::to_json(session.accounts()?, include_secrets)?
    };
    transfer::write_export(path, &text)
}

pub fn launch_riot() -> Result<()> {
    let exe = paths::riot_client_exe().ok_or(Error::Invalid("Riot Client não encontrado"))?;
    Command::new(exe).spawn().map_err(Error::Io)?;
    Ok(())
}

pub fn launch_league() -> Result<()> {
    let exe = paths::riot_client_exe().ok_or(Error::Invalid("Riot Client não encontrado"))?;
    Command::new(exe)
        .args([
            "--launch-product=league_of_legends",
            "--launch-patchline=live",
        ])
        .spawn()
        .map_err(Error::Io)?;
    Ok(())
}

fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 320
        && !login.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn mask_email(email: &str) -> String {
    if let Some((local, domain)) = email.split_once('@') {
        let first = local.chars().next().unwrap_or('*');
        format!("{first}***@{domain}")
    } else {
        let first = email.chars().next().unwrap_or('*');
        format!("{first}***")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Account, SecretString, VaultPayload};
    use crate::vault::storage::Vault;

    fn accounts() -> Vec<Account> {
        vec![
            Account::new(
                "a@example.invalid".to_owned(),
                SecretString::from("x"),
                "Alpha".to_owned(),
            ),
            Account::new(
                "b@example.invalid".to_owned(),
                SecretString::from("y"),
                "Beta".to_owned(),
            ),
        ]
    }

    #[test]
    fn selector_prefers_email_and_uuid() {
        let list = accounts();
        assert_eq!(
            find_account(&list, "a@example.invalid").unwrap().label,
            "Alpha"
        );
        assert_eq!(
            find_account(&list, &list[1].id.to_string()).unwrap().label,
            "Beta"
        );
    }

    #[test]
    fn duplicate_label_is_ambiguous() {
        let mut list = accounts();
        list[1].label = "Alpha".to_owned();
        assert!(matches!(
            find_account(&list, "Alpha"),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn add_and_remove_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut session = VaultSession::new(path);
        session.create("senha forte").unwrap();
        let id = add_account(&mut session, "Conta", "x@example.invalid", "segredo").unwrap();
        assert_eq!(session.accounts().unwrap().len(), 1);
        remove_account(&mut session, &id.to_string()).unwrap();
        assert!(session.accounts().unwrap().is_empty());
    }

    #[test]
    fn update_rejects_duplicate_email_and_sets_server() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut session = VaultSession::new(path);
        session.create("senha forte").unwrap();
        let id = add_account(&mut session, "Conta", "x@example.invalid", "segredo").unwrap();
        add_account(&mut session, "Outra", "y@example.invalid", "segredo2").unwrap();
        update_account(
            &mut session,
            &id.to_string(),
            Some("Nova"),
            Some("y@example.invalid"),
            None,
            None,
            None,
        )
        .unwrap_err();
        update_account(
            &mut session,
            &id.to_string(),
            Some("Nova"),
            None,
            Some("BR"),
            Some("nota"),
            Some(&["smurf".to_owned()]),
        )
        .unwrap();
        let account = find_account(session.accounts().unwrap(), &id.to_string()).unwrap();
        assert_eq!(account.label, "Nova");
        assert_eq!(account.server.as_ref().unwrap().value, "BR");
        assert_eq!(account.notes, "nota");
        assert_eq!(account.tags, vec!["smurf"]);
    }

    #[test]
    fn accepts_riot_username_login() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let mut session = VaultSession::new(path);
        session.create("senha forte").unwrap();
        let id = add_account(&mut session, "Principal", "Hunter01", "segredo").unwrap();
        let account = find_account(session.accounts().unwrap(), &id.to_string()).unwrap();
        assert_eq!(account.email, "Hunter01");
        assert_eq!(mask_email("Hunter01"), "H***");
        assert!(add_account(&mut session, "Duplicada", "hunter01", "outra").is_err());
        assert!(add_account(&mut session, "Inválida", "com espaço", "outra").is_err());
    }

    #[test]
    fn email_is_masked() {
        assert_eq!(mask_email("abc@example.invalid"), "a***@example.invalid");
    }

    #[allow(dead_code)]
    fn _payload() -> VaultPayload {
        VaultPayload::empty()
    }

    #[allow(dead_code)]
    fn _vault(path: &Path) {
        let _ = Vault::create(path, "x", VaultPayload::empty());
    }
}
