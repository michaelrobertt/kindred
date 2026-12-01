use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Serialize;
use tauri::State;
use uuid::Uuid;
use zeroize::Zeroizing;

use riftvault::error::Error;
use riftvault::lcu;
use riftvault::login::{self, LoginBackend, LoginOptions};
use riftvault::model::{Account, Provenanced, Rank, Settings};
use riftvault::paths;
use riftvault::platform::remember;
use riftvault::service;
use riftvault::vault::session::VaultSession;
use riftvault::vault::storage::read_envelope;

type Shared = Arc<Mutex<Inner>>;

pub struct Inner {
    session: Option<VaultSession>,
    clipboard: Option<Zeroizing<String>>,
}

impl Inner {
    pub fn shutdown(&mut self) {
        self.session = None;
        if let Some(secret) = self.clipboard.take() {
            clear_clipboard(secret.as_str());
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub path: PathBuf,
    pub inner: Shared,
}

impl AppState {
    pub fn new() -> Result<Self, String> {
        let path = paths::default_vault_path().map_err(error_text)?;
        // Cofres sem senha mestra abrem direto: a chave é protegida pelo DPAPI
        // do usuário Windows atual. Falha de DPAPI mantém a tela de abertura.
        let envelope = read_envelope(&path).ok();
        let device_vault = envelope
            .as_ref()
            .map(|envelope| envelope.key_wrap.is_some())
            .unwrap_or(false);
        let session = if device_vault {
            let mut candidate = VaultSession::new(path.clone());
            candidate.unlock_device().ok().map(|_| candidate)
        } else if envelope.is_some() {
            // "Lembrar neste dispositivo" guarda a senha mestra selada pelo
            // DPAPI do usuário atual. Se o blob não abrir, seguimos para a
            // tela de desbloqueio sem apagar o arquivo.
            match remember::load() {
                Ok(Some(password)) => {
                    let mut candidate = VaultSession::new(path.clone());
                    candidate.unlock(password.expose()).ok().map(|_| candidate)
                }
                _ => None,
            }
        } else {
            None
        };
        Ok(Self {
            path,
            inner: Arc::new(Mutex::new(Inner {
                session,
                clipboard: None,
            })),
        })
    }
}

#[derive(Serialize, Clone)]
pub struct VaultStatus {
    pub exists: bool,
    pub unlocked: bool,
    pub path: String,
    pub data_dir: String,
    pub account_count: usize,
    pub settings: Settings,
    pub version: String,
    pub has_master_password: bool,
    pub remember_device: bool,
}

#[derive(Serialize, Clone)]
pub struct AccountSummary {
    pub id: String,
    pub label: String,
    pub masked_email: String,
    pub server: Option<String>,
    pub level: Option<u32>,
    pub profile_icon_id: Option<u32>,
    pub profile_icon_data: Option<String>,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    pub tags: Vec<String>,
    pub riot_id: Option<String>,
    pub identity_bound: bool,
    pub last_sync_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, Clone)]
pub struct AccountDetail {
    pub id: String,
    pub label: String,
    pub email: String,
    pub masked_email: String,
    pub tags: Vec<String>,
    pub notes: String,
    pub has_password: bool,
    pub identity_bound: bool,
    pub riot_id: Option<Provenanced<String>>,
    pub server: Option<Provenanced<String>>,
    pub level: Option<Provenanced<u32>>,
    pub profile_icon_id: Option<Provenanced<u32>>,
    pub profile_icon_data: Option<String>,
    pub solo: Option<Provenanced<Rank>>,
    pub flex: Option<Provenanced<Rank>>,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct LoginResult {
    pub backend: String,
    pub authenticated: bool,
    pub needs_interaction: bool,
    pub dry_run: bool,
    pub note: String,
}

#[derive(Serialize, Default)]
pub struct SyncResult {
    pub identity_bound: bool,
    pub riot_id: bool,
    pub server: bool,
    pub level: bool,
    pub solo: bool,
    pub flex: bool,
}

#[derive(Serialize)]
pub struct LogoutResult {
    pub authorization_revoked: bool,
    pub session_destroyed: bool,
}

#[derive(Serialize)]
pub struct LcuStatus {
    pub riot: bool,
    pub league: bool,
}

#[derive(Serialize)]
pub struct ClipboardResult {
    pub seconds: u64,
}

fn error_text(error: Error) -> String {
    error.to_string()
}

fn lock_inner(inner: &Shared) -> Result<MutexGuard<'_, Inner>, String> {
    inner
        .lock()
        .map_err(|_| "estado interno indisponível".to_owned())
}

async fn run_blocking<T, F>(inner: Shared, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&mut Inner) -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = lock_inner(&inner)?;
        f(&mut guard)
    })
    .await
    .map_err(|error| format!("falha interna: {error}"))?
}

fn clear_clipboard(secret: &str) {
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        if clipboard.get_text().ok().as_deref() == Some(secret) {
            let _ = clipboard.clear();
        }
    }
}

fn lock_if_expired(inner: &mut Inner) {
    let expired = inner
        .session
        .as_ref()
        .is_some_and(VaultSession::should_auto_lock);
    if expired {
        inner.session = None;
        if let Some(secret) = inner.clipboard.take() {
            clear_clipboard(secret.as_str());
        }
    }
}

fn require_session(inner: &mut Inner) -> Result<&mut VaultSession, String> {
    lock_if_expired(inner);
    inner
        .session
        .as_mut()
        .ok_or_else(|| "KINDRED bloqueado".to_owned())
}

fn status_for(path: &Path, inner: &mut Inner) -> VaultStatus {
    lock_if_expired(inner);
    let (account_count, settings) = match inner.session.as_ref() {
        Some(session) => match session.payload() {
            Ok(payload) => (payload.accounts.len(), payload.settings.clone()),
            Err(_) => (0, Settings::default()),
        },
        None => (0, Settings::default()),
    };
    let data_dir = path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .display()
        .to_string();
    let has_master_password = match inner.session.as_ref() {
        Some(session) => session.has_master_password().unwrap_or(true),
        None => read_envelope(path)
            .map(|envelope| envelope.key_wrap.is_none())
            .unwrap_or(true),
    };
    VaultStatus {
        exists: path.exists(),
        unlocked: inner.session.is_some(),
        path: path.display().to_string(),
        data_dir,
        account_count,
        settings,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        has_master_password,
        remember_device: has_master_password && remember::exists(),
    }
}

/// Mantém o arquivo "lembrar" e a preferência coerentes com os dados locais.
/// Falha de DPAPI não derruba o desbloqueio: o status reporta o estado real.
fn sync_remember(session: &mut VaultSession, password: Option<&str>, requested: Option<bool>) {
    if !session.has_master_password().unwrap_or(false) {
        let _ = remember::clear();
        if let Ok(payload) = session.payload() {
            let mut settings = payload.settings.clone();
            settings.remember_device = false;
            let _ = service::update_settings(session, settings);
        }
        return;
    }
    let mut settings = match session.payload() {
        Ok(payload) => payload.settings.clone(),
        Err(_) => return,
    };
    match requested {
        Some(true) => match password {
            Some(password) if remember::save(password).is_ok() => {
                settings.remember_device = true;
            }
            _ => {
                let _ = remember::clear();
                settings.remember_device = false;
            }
        },
        Some(false) => {
            let _ = remember::clear();
            settings.remember_device = false;
        }
        None => {
            settings.remember_device = remember::exists();
        }
    }
    let _ = service::update_settings(session, settings);
}

fn summary_from(account: &Account) -> AccountSummary {
    AccountSummary {
        id: account.id.to_string(),
        label: account.display_name().to_owned(),
        masked_email: service::mask_email(&account.email),
        server: account.server.as_ref().map(|value| value.value.clone()),
        level: account.level.as_ref().map(|value| value.value),
        profile_icon_id: account.profile_icon_id.as_ref().map(|value| value.value),
        profile_icon_data: account.profile_icon_data.clone(),
        solo: account.solo.as_ref().map(|value| value.value.clone()),
        flex: account.flex.as_ref().map(|value| value.value.clone()),
        tags: account.tags.clone(),
        riot_id: account.riot_id.as_ref().map(|value| value.value.clone()),
        identity_bound: account.puuid_hash.is_some(),
        last_sync_at: account.last_sync_at,
    }
}

fn detail_from(account: &Account) -> AccountDetail {
    AccountDetail {
        id: account.id.to_string(),
        label: account.display_name().to_owned(),
        email: account.email.clone(),
        masked_email: service::mask_email(&account.email),
        tags: account.tags.clone(),
        notes: account.notes.clone(),
        has_password: !account.password.is_empty(),
        identity_bound: account.puuid_hash.is_some(),
        riot_id: account.riot_id.clone(),
        server: account.server.clone(),
        level: account.level.clone(),
        profile_icon_id: account.profile_icon_id.clone(),
        profile_icon_data: account.profile_icon_data.clone(),
        solo: account.solo.clone(),
        flex: account.flex.clone(),
        last_sync_at: account.last_sync_at,
        last_login_at: account.last_login_at,
        created_at: account.created_at,
        updated_at: account.updated_at,
    }
}

#[tauri::command]
pub async fn vault_status(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let path = state.path.clone();
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| Ok(status_for(&path, inner))).await
}

#[tauri::command]
pub async fn create_vault(
    state: State<'_, AppState>,
    master: Option<String>,
    remember: Option<bool>,
) -> Result<VaultStatus, String> {
    let path = state.path.clone();
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let mut session = VaultSession::new(path.clone());
        let password = master
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        match password.as_deref() {
            Some(master) => {
                let master = Zeroizing::new(master.to_owned());
                session.create(master.as_str()).map_err(error_text)?;
            }
            None => session.create_device().map_err(error_text)?,
        }
        sync_remember(
            &mut session,
            password.as_deref(),
            Some(remember.unwrap_or(false)),
        );
        inner.session = Some(session);
        Ok(status_for(&path, inner))
    })
    .await
}

#[tauri::command]
pub async fn unlock_vault(
    state: State<'_, AppState>,
    master: Option<String>,
    remember: Option<bool>,
) -> Result<VaultStatus, String> {
    let path = state.path.clone();
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let mut session = VaultSession::new(path.clone());
        let password = master
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        match password.as_deref() {
            Some(master) => {
                let master = Zeroizing::new(master.to_owned());
                session.unlock(master.as_str()).map_err(error_text)?;
            }
            None => session.unlock_device().map_err(error_text)?,
        }
        sync_remember(&mut session, password.as_deref(), remember);
        inner.session = Some(session);
        Ok(status_for(&path, inner))
    })
    .await
}

#[tauri::command]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let path = state.path.clone();
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        inner.session = None;
        if let Some(secret) = inner.clipboard.take() {
            clear_clipboard(secret.as_str());
        }
        Ok(status_for(&path, inner))
    })
    .await
}

#[tauri::command]
pub async fn check_auto_lock(state: State<'_, AppState>) -> Result<bool, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let expired = inner
            .session
            .as_ref()
            .is_some_and(VaultSession::should_auto_lock);
        if expired {
            lock_if_expired(inner);
        }
        Ok(expired)
    })
    .await
}

#[tauri::command]
pub async fn touch_vault(state: State<'_, AppState>) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        if let Some(session) = inner.session.as_mut() {
            session.touch();
        }
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountSummary>, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let session = require_session(inner)?;
        let accounts = session.accounts().map_err(error_text)?;
        let mut result: Vec<AccountSummary> = accounts.iter().map(summary_from).collect();
        result.sort_by_key(|a| a.label.to_lowercase());
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn account_detail(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<AccountDetail, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let id = parse_id(&account_id)?;
        let session = require_session(inner)?;
        let account = session.account(id).map_err(error_text)?;
        Ok(detail_from(account))
    })
    .await
}

#[tauri::command]
pub async fn add_account(
    state: State<'_, AppState>,
    label: String,
    email: String,
    password: String,
) -> Result<String, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let password = Zeroizing::new(password);
        let session = require_session(inner)?;
        let id =
            service::add_account(session, &label, &email, password.as_str()).map_err(error_text)?;
        session.touch();
        Ok(id.to_string())
    })
    .await
}

#[tauri::command]
pub async fn update_account(
    state: State<'_, AppState>,
    account_id: String,
    label: String,
    email: String,
    server: String,
    notes: String,
    tags: Vec<String>,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        if label.trim().is_empty() {
            return Err("o rótulo não pode ficar vazio".to_owned());
        }
        let session = require_session(inner)?;
        service::update_account(
            session,
            &account_id,
            Some(&label),
            Some(&email),
            Some(&server),
            Some(&notes),
            Some(&tags),
        )
        .map_err(error_text)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_account(
    state: State<'_, AppState>,
    account_id: String,
    confirmed: bool,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        if !confirmed {
            return Err("confirmação explícita necessária".to_owned());
        }
        let session = require_session(inner)?;
        service::remove_account(session, &account_id).map_err(error_text)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_account_password(
    state: State<'_, AppState>,
    account_id: String,
    password: String,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let password = Zeroizing::new(password);
        let session = require_session(inner)?;
        service::set_password(session, &account_id, password.as_str()).map_err(error_text)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn change_master_password_ui(
    state: State<'_, AppState>,
    current_password: String,
    new_password: String,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let current = Zeroizing::new(current_password);
        let new = Zeroizing::new(new_password);
        if new.len() < 12 {
            return Err("a nova senha mestra deve ter pelo menos 12 caracteres".to_owned());
        }
        let session = require_session(inner)?;
        if session.has_master_password().map_err(error_text)? {
            let path = session.path().to_path_buf();
            let mut check = VaultSession::new(path);
            check.unlock(current.as_str()).map_err(error_text)?;
        }
        let was_remembered = remember::exists();
        session.change_password(new.as_str()).map_err(error_text)?;
        sync_remember(session, Some(new.as_str()), Some(was_remembered));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_master_password(
    state: State<'_, AppState>,
    current_password: String,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let current = Zeroizing::new(current_password);
        let session = require_session(inner)?;
        if !session.has_master_password().map_err(error_text)? {
            return Err("o KINDRED já está sem senha mestra".to_owned());
        }
        let path = session.path().to_path_buf();
        let mut check = VaultSession::new(path);
        check.unlock(current.as_str()).map_err(error_text)?;
        session.disable_password().map_err(error_text)?;
        sync_remember(session, None, Some(false));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn forget_remembered_password(state: State<'_, AppState>) -> Result<bool, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        remember::clear().map_err(error_text)?;
        if let Some(session) = inner.session.as_mut() {
            let mut settings = session.payload().map_err(error_text)?.settings.clone();
            settings.remember_device = false;
            service::update_settings(session, settings).map_err(error_text)?;
        }
        Ok(false)
    })
    .await
}

#[tauri::command]
pub async fn copy_password(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<ClipboardResult, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let id = parse_id(&account_id)?;
        let (secret, seconds) = {
            let session = require_session(inner)?;
            let account = session.account(id).map_err(error_text)?;
            let seconds = session
                .payload()
                .map_err(error_text)?
                .settings
                .clipboard_clear_seconds;
            (
                Zeroizing::new(account.password.expose().to_owned()),
                seconds,
            )
        };
        let mut clipboard =
            arboard::Clipboard::new().map_err(|_| "clipboard indisponível".to_owned())?;
        clipboard
            .set_text(secret.as_str())
            .map_err(|_| "não foi possível copiar para o clipboard".to_owned())?;
        drop(clipboard);
        inner.clipboard = Some(secret.clone());
        if seconds > 0 {
            let value = secret.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(seconds));
                clear_clipboard(value.as_str());
            });
        }
        Ok(ClipboardResult { seconds })
    })
    .await
}

#[tauri::command]
pub async fn copy_username(
    state: State<'_, AppState>,
    account_id: String,
) -> Result<ClipboardResult, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let id = parse_id(&account_id)?;
        let (username, seconds) = {
            let session = require_session(inner)?;
            let account = session.account(id).map_err(error_text)?;
            let seconds = session
                .payload()
                .map_err(error_text)?
                .settings
                .clipboard_clear_seconds;
            (Zeroizing::new(account.email.clone()), seconds)
        };
        let mut clipboard =
            arboard::Clipboard::new().map_err(|_| "clipboard indisponível".to_owned())?;
        clipboard
            .set_text(username.as_str())
            .map_err(|_| "não foi possível copiar para o clipboard".to_owned())?;
        drop(clipboard);
        inner.clipboard = Some(username.clone());
        if seconds > 0 {
            let value = username.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(seconds));
                clear_clipboard(value.as_str());
            });
        }
        Ok(ClipboardResult { seconds })
    })
    .await
}

#[tauri::command]
pub async fn sync_account(
    state: State<'_, AppState>,
    account_id: String,
    bind: bool,
) -> Result<SyncResult, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let session = require_session(inner)?;
        let report = service::sync_account(session, &account_id, bind).map_err(error_text)?;
        Ok(SyncResult {
            identity_bound: report.identity_bound,
            riot_id: report.riot_id,
            server: report.server,
            level: report.level,
            solo: report.solo,
            flex: report.flex,
        })
    })
    .await
}

#[tauri::command]
pub async fn login_account(
    state: State<'_, AppState>,
    account_id: String,
    backend: String,
    dry_run: bool,
    allow_clipboard_fallback: bool,
) -> Result<LoginResult, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let backend: LoginBackend = backend.parse().map_err(error_text)?;
        let options = LoginOptions {
            backend,
            dry_run,
            allow_clipboard_fallback,
            panic_hotkey: true,
        };
        let session = require_session(inner)?;
        let report = login::login_account(session, &account_id, &options).map_err(error_text)?;
        Ok(LoginResult {
            backend: report.backend.to_owned(),
            authenticated: report.authenticated,
            needs_interaction: report.needs_interaction,
            dry_run: report.dry_run,
            note: report.note,
        })
    })
    .await
}

#[tauri::command]
pub async fn logout_riot(confirmed: bool) -> Result<LogoutResult, String> {
    if !confirmed {
        return Err("confirmação explícita necessária".to_owned());
    }
    let outcome = tauri::async_runtime::spawn_blocking(|| login::logout_account(true))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)?;
    Ok(LogoutResult {
        authorization_revoked: outcome.authorization_revoked,
        session_destroyed: outcome.session_destroyed,
    })
}

#[tauri::command]
pub async fn launch_riot() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(service::launch_riot)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn launch_league() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(service::launch_league)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let session = require_session(inner)?;
        Ok(session.payload().map_err(error_text)?.settings.clone())
    })
    .await
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        if !(1..=1440).contains(&settings.auto_lock_minutes) {
            return Err("auto-lock deve ficar entre 1 e 1440 minutos".to_owned());
        }
        if settings.clipboard_clear_seconds > 600 {
            return Err("limpeza do clipboard deve ser de no máximo 600 segundos".to_owned());
        }
        if !(5..=300).contains(&settings.lcu_poll_seconds) {
            return Err("intervalo da LCU deve ficar entre 5 e 300 segundos".to_owned());
        }
        let session = require_session(inner)?;
        service::update_settings(session, settings.clone()).map_err(error_text)?;
        session.set_timeout_minutes(settings.auto_lock_minutes);
        Ok(settings)
    })
    .await
}

#[derive(Serialize)]
pub struct ImportResult {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

#[tauri::command]
pub async fn export_accounts(
    state: State<'_, AppState>,
    path: String,
    csv: bool,
    include_secrets: bool,
) -> Result<(), String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let session = require_session(inner)?;
        service::export_file(session, Path::new(&path), csv, include_secrets).map_err(error_text)
    })
    .await
}

#[tauri::command]
pub async fn import_accounts(
    state: State<'_, AppState>,
    path: String,
    csv: bool,
    replace: bool,
) -> Result<ImportResult, String> {
    let inner = state.inner.clone();
    run_blocking(inner, move |inner| {
        let session = require_session(inner)?;
        let summary =
            service::import_file(session, Path::new(&path), csv, replace).map_err(error_text)?;
        Ok(ImportResult {
            added: summary.added,
            updated: summary.updated,
            skipped: summary.skipped,
        })
    })
    .await
}

#[tauri::command]
pub async fn pick_path(kind: String, format: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let csv = format.eq_ignore_ascii_case("csv");
        let (label, extension) = if csv {
            ("CSV", "csv")
        } else {
            ("JSON", "json")
        };
        let dialog = rfd::FileDialog::new()
            .add_filter(label, &[extension])
            .set_title(if kind == "export" {
                "Exportar contas"
            } else {
                "Importar contas"
            });
        let path = if kind == "export" {
            dialog
                .set_file_name(format!("riftvault-export.{extension}"))
                .save_file()
        } else {
            dialog.pick_file()
        };
        Ok(path.map(|value| value.display().to_string()))
    })
    .await
    .map_err(|error| format!("falha interna: {error}"))?
}

#[tauri::command]
pub async fn probe_lcu() -> Result<LcuStatus, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let league = lcu::detect_league(Duration::from_secs(2)).is_ok();
        let riot = lcu::detect_riot(Duration::from_secs(2)).is_ok();
        LcuStatus { league, riot }
    })
    .await
    .map_err(|error| format!("falha interna: {error}"))
}

#[tauri::command]
pub async fn open_data_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state
        .path
        .parent()
        .ok_or_else(|| "pasta de dados indisponível".to_owned())?
        .to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("não foi possível abrir a pasta: {error}"))
    })
    .await
    .map_err(|error| format!("falha interna: {error}"))?
}

#[tauri::command]
pub async fn live_overview() -> Result<lcu::live::LiveOverview, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::overview)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_champions() -> Result<Vec<lcu::live::ChampionSummary>, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::champions)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_matches(limit: usize) -> Result<Vec<lcu::live::MatchSummary>, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::matches(limit))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_accept_ready() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(lcu::live::accept_ready_check)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_status(message: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_status(&message))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_icon(icon_id: u64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_icon(icon_id))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_profile_visual() -> Result<lcu::live::ProfileVisual, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::profile_visual)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_profile_icons() -> Result<lcu::live::ProfileIcons, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::profile_icons)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_champion_visuals() -> Result<Vec<lcu::live::ChampionVisual>, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::champion_visuals)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_champion_skins(champion_id: u64) -> Result<Vec<lcu::live::SkinVisual>, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::champion_skins(champion_id))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_background(skin_id: u64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_background(skin_id))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_profile_banners() -> Result<lcu::live::ProfileBanners, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::profile_banners)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_regalia_banner(banner_type: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_regalia_banner(banner_type))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_champ_select_state() -> Result<lcu::live::ChampSelectState, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::champ_select_state)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_champ_select_action(
    action_id: i64,
    champion_id: i64,
    complete: bool,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        lcu::live::champ_select_action(action_id, champion_id, complete)
    })
    .await
    .map_err(|error| format!("falha interna: {error}"))?
    .map_err(error_text)
}

#[tauri::command]
pub async fn live_dodge_champ_select() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(lcu::live::dodge_champ_select)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_restart_client_ux() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(lcu::live::restart_client_ux)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_presence(availability: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_presence(&availability))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_friends() -> Result<Vec<lcu::live::FriendSummary>, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::friends)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_remove_friend(friend_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::remove_friend(&friend_id))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_remove_friends(
    friend_ids: Vec<String>,
) -> Result<lcu::live::FriendRemoval, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::remove_friends(friend_ids))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_remove_all_friends() -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::remove_all_friends)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_challenge_tokens() -> Result<lcu::live::ChallengeTokens, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::challenge_tokens)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_challenge_tokens(
    ids: Vec<u64>,
) -> Result<lcu::live::ChallengeTokens, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_challenge_tokens(ids))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_challenge_titles() -> Result<lcu::live::ChallengeTitles, String> {
    tauri::async_runtime::spawn_blocking(lcu::live::challenge_titles)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_challenge_title(
    title_id: String,
) -> Result<lcu::live::ChallengeTitles, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_challenge_title(title_id))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_set_challenge_level(level: String, points: u64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::set_challenge_level(&level, points))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[tauri::command]
pub async fn live_asset_data(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || lcu::live::asset_data_url(&path))
        .await
        .map_err(|error| format!("falha interna: {error}"))?
        .map_err(error_text)
}

#[derive(Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub notes: String,
}

#[derive(serde::Deserialize)]
struct GithubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(serde::Deserialize)]
struct GithubAsset {
    #[serde(default)]
    name: String,
    #[serde(default)]
    browser_download_url: String,
}

fn version_parts(raw: &str) -> Option<Vec<u64>> {
    let core = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()?;
    if core.is_empty() {
        return None;
    }
    core.split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

fn version_is_newer(latest: &str, current: &str) -> bool {
    let Some(latest) = version_parts(latest) else {
        return false;
    };
    let Some(current) = version_parts(current) else {
        return false;
    };
    for index in 0..latest.len().max(current.len()) {
        let left = latest.get(index).copied().unwrap_or(0);
        let right = current.get(index).copied().unwrap_or(0);
        if left != right {
            return left > right;
        }
    }
    false
}

#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(check_update_blocking)
        .await
        .map_err(|error| format!("falha interna: {error}"))?
}

fn check_update_blocking() -> Result<UpdateInfo, String> {
    const ENDPOINT: &str = "https://api.github.com/repos/michaelrobertt/kindred/releases/latest";
    let current_version = env!("CARGO_PKG_VERSION").to_owned();
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("KINDRED/{current_version}"))
        .build()
        .map_err(|_| "não foi possível iniciar a verificação de atualizações".to_owned())?;
    let response = client.get(ENDPOINT).send().map_err(|error| {
        if error.is_timeout() {
            "A verificação demorou demais. Tente novamente em instantes.".to_owned()
        } else {
            "Sem conexão com o GitHub. Confira sua internet e tente de novo.".to_owned()
        }
    })?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("Ainda não há uma versão pública para comparar.".to_owned());
    }
    if response.status() == reqwest::StatusCode::FORBIDDEN
        || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        return Err("O GitHub limitou as verificações agora. Tente mais tarde.".to_owned());
    }
    if !response.status().is_success() {
        return Err(format!(
            "O GitHub respondeu HTTP {}. Tente novamente mais tarde.",
            response.status().as_u16()
        ));
    }
    let release: GithubRelease = response
        .json()
        .map_err(|_| "O GitHub devolveu uma resposta inesperada.".to_owned())?;
    if release.tag_name.trim().is_empty() {
        return Err("A release mais recente não informou uma versão.".to_owned());
    }
    let download_url = release
        .assets
        .iter()
        .find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            name.starts_with("kindred-setup-") && name.ends_with(".exe")
        })
        .map(|asset| asset.browser_download_url.clone())
        .filter(|url| !url.is_empty())
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| asset.name.to_ascii_lowercase().ends_with(".exe"))
                .map(|asset| asset.browser_download_url.clone())
        });
    Ok(UpdateInfo {
        current_version: current_version.clone(),
        latest_version: release
            .tag_name
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_owned(),
        available: version_is_newer(&release.tag_name, &current_version),
        release_url: release.html_url,
        download_url,
        notes: release.body.unwrap_or_default(),
    })
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    let url = url.trim();
    if url.len() > 2048
        || !url.starts_with("https://")
        || url.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err("link inválido".to_owned());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map(|_| ())
            .map_err(|_| "não foi possível abrir o navegador".to_owned())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|_| "não foi possível abrir o navegador".to_owned())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|_| "não foi possível abrir o navegador".to_owned())
    }
}

fn parse_id(value: &str) -> Result<Uuid, String> {
    Uuid::parse_str(value.trim()).map_err(|_| "identificador de conta inválido".to_owned())
}

#[cfg(test)]
mod tests {
    use super::version_is_newer;

    #[test]
    fn update_version_comparison_ignores_prefix_and_suffix() {
        assert!(version_is_newer("v0.3.0", "0.2.9"));
        assert!(version_is_newer("1.0", "0.9.9"));
        assert!(version_is_newer("0.3.1-beta.1", "0.3.0"));
        assert!(!version_is_newer("v0.2.0", "0.3.0"));
        assert!(!version_is_newer("0.3.0", "0.3.0"));
        assert!(!version_is_newer("versão inválida", "0.3.0"));
    }
}
