pub mod flow;
pub mod hotkey;
pub mod input;
pub mod ui;

use std::str::FromStr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use chrono::Utc;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::lcu::rso::{self, LoginOutcome, LogoutOutcome};
use crate::lcu::sync::platform_id;
use crate::lcu::{detect_riot, LcuClient};
use crate::model::Account;
use crate::service;
use crate::vault::session::VaultSession;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginBackend {
    Auto,
    Rso,
    Ui,
}

impl LoginBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Rso => "rso",
            Self::Ui => "ui",
        }
    }
}

impl FromStr for LoginBackend {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "rso" => Ok(Self::Rso),
            "ui" | "uia" => Ok(Self::Ui),
            _ => Err(Error::Invalid("backend de login inválido (auto|rso|ui)")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoginOptions {
    pub backend: LoginBackend,
    pub dry_run: bool,
    pub allow_clipboard_fallback: bool,
    pub panic_hotkey: bool,
}

impl Default for LoginOptions {
    fn default() -> Self {
        Self {
            backend: LoginBackend::Auto,
            dry_run: false,
            allow_clipboard_fallback: false,
            panic_hotkey: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginReport {
    pub backend: &'static str,
    pub authenticated: bool,
    pub needs_interaction: bool,
    pub dry_run: bool,
    pub note: String,
}

impl LoginReport {
    pub fn ui(note: &str) -> Self {
        Self {
            backend: "ui",
            authenticated: true,
            needs_interaction: false,
            dry_run: false,
            note: note.to_owned(),
        }
    }

    pub fn rso(note: &str) -> Self {
        Self {
            backend: "rso",
            authenticated: true,
            needs_interaction: false,
            dry_run: false,
            note: note.to_owned(),
        }
    }

    pub fn dry_run() -> Self {
        Self {
            backend: "ui",
            authenticated: false,
            needs_interaction: false,
            dry_run: true,
            note: "dry-run: formulário localizado e foco confirmado; nenhum segredo digitado"
                .to_owned(),
        }
    }

    pub fn needs_interaction(note: &str) -> Self {
        Self {
            backend: "rso",
            authenticated: false,
            needs_interaction: true,
            dry_run: false,
            note: note.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Username,
    Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypingMethod {
    Unicode,
    Scancode,
    Clipboard,
}

fn ensure_riot_client(dry_run: bool) -> Result<LcuClient> {
    if let Ok((_, client)) = detect_riot(Duration::from_secs(1)) {
        return Ok(client);
    }
    if !dry_run {
        service::launch_riot()?;
    }
    for _ in 0..45 {
        if let Ok((_, client)) = detect_riot(Duration::from_secs(2)) {
            return Ok(client);
        }
        sleep(Duration::from_secs(1));
    }
    Err(Error::Lcu("Riot Client não ficou pronto a tempo"))
}

fn account_platform(account: &Account, client: &LcuClient) -> Result<&'static str> {
    if let Some(server) = &account.server {
        if !server.value.trim().is_empty() {
            return platform_id(&server.value);
        }
    }
    let value: Value = client.get("/riotclient/region-locale")?;
    let region = value
        .get("region")
        .and_then(Value::as_str)
        .ok_or(Error::Invalid("região do Riot Client indisponível"))?;
    platform_id(region)
}

fn mark_login(session: &mut VaultSession, id: uuid::Uuid) -> Result<()> {
    session.mutate(|payload| {
        if let Some(account) = payload.accounts.iter_mut().find(|a| a.id == id) {
            account.last_login_at = Some(Utc::now());
            account.touch();
        }
    })?;
    session.save()
}

fn discover_ui(panic: Arc<AtomicBool>) -> Result<ui::UiSurface> {
    let mut last = Error::Automation("janela do Riot Client não encontrada");
    for _ in 0..20 {
        match ui::UiSurface::discover(Arc::clone(&panic)) {
            Ok(surface) => return Ok(surface),
            Err(error) => last = error,
        }
        sleep(Duration::from_millis(500));
    }
    Err(last)
}

fn login_with_ui(
    session: &mut VaultSession,
    account: &Account,
    options: &LoginOptions,
    note: &str,
) -> Result<LoginReport> {
    let panic = if options.dry_run || !options.panic_hotkey {
        Arc::new(AtomicBool::new(false))
    } else {
        hotkey::start()?
    };
    let surface = discover_ui(panic)?;
    let mut report = flow::perform(&surface, &account.email, account.password.expose(), options)?;
    if report.dry_run {
        report.note = if note.is_empty() {
            report.note
        } else {
            format!("{note}; {}", report.note)
        };
        return Ok(report);
    }
    if report.authenticated {
        mark_login(session, account.id)?;
        if !note.is_empty() {
            report.note = format!("{note}; {}", report.note);
        }
    }
    Ok(report)
}

pub fn login_account(
    session: &mut VaultSession,
    selector: &str,
    options: &LoginOptions,
) -> Result<LoginReport> {
    let account = service::find_account(session.accounts()?, selector)?.clone();
    if account.email.trim().is_empty() || account.password.is_empty() {
        return Err(Error::Invalid("conta sem email ou senha"));
    }

    if options.backend == LoginBackend::Rso && options.dry_run {
        let client = ensure_riot_client(false)?;
        let _ = account_platform(&account, &client)?;
        return Ok(LoginReport {
            backend: "rso",
            authenticated: false,
            needs_interaction: false,
            dry_run: true,
            note: "dry-run: RSO e platformId validados; nenhuma credencial enviada".to_owned(),
        });
    }

    let client = ensure_riot_client(options.dry_run)?;
    let mut rso_note = String::new();
    if options.backend != LoginBackend::Ui {
        match rso::session(&client) {
            Ok(current) if current.authenticated() => {
                return Ok(LoginReport::rso("sessão já autenticada no Riot Client"));
            }
            Ok(current) if current.needs_multifactor() => {
                if options.backend == LoginBackend::Rso {
                    return Ok(LoginReport::needs_interaction(
                        "Riot exige 2FA/captcha; conclua no Riot Client e tente novamente",
                    ));
                }
                rso_note = "RSO exigiu interação; usando UI".to_owned();
            }
            _ => {}
        }

        if rso_note.is_empty() {
            match account_platform(&account, &client) {
                Ok(platform) => {
                    match rso::login(&client, &account.email, &account.password, platform) {
                        Ok(LoginOutcome::Authenticated) => {
                            mark_login(session, account.id)?;
                            return Ok(LoginReport::rso("login RSO confirmado"));
                        }
                        Ok(LoginOutcome::NeedsInteraction(reason)) => {
                            if options.backend == LoginBackend::Rso {
                                return Ok(LoginReport::needs_interaction(&format!(
                                    "Riot exige interação: {reason}"
                                )));
                            }
                            rso_note = format!("RSO exigiu interação ({reason}); usando UI");
                        }
                        Ok(LoginOutcome::Failed { status, code }) => {
                            if status == 429 {
                                return Err(Error::Lcu(
                                    "Riot limitou tentativas; aguarde antes de tentar novamente",
                                ));
                            }
                            if options.backend == LoginBackend::Rso {
                                let detail = code.unwrap_or_else(|| format!("HTTP {status}"));
                                return Err(Error::LcuDetail(format!(
                                    "RSO recusou o login: {detail}"
                                )));
                            }
                            rso_note = format!("RSO indisponível (HTTP {status}); usando UI");
                        }
                        Err(error) => {
                            if options.backend == LoginBackend::Rso {
                                return Err(error);
                            }
                            rso_note = "RSO indisponível; usando UI".to_owned();
                        }
                    }
                }
                Err(error) => {
                    if options.backend == LoginBackend::Rso {
                        return Err(error);
                    }
                    rso_note = "região RSO indisponível; usando UI".to_owned();
                }
            }
        }
    }

    if options.backend == LoginBackend::Rso {
        return Ok(LoginReport::needs_interaction(
            "RSO não concluiu; use --backend ui para o fallback de interface",
        ));
    }
    login_with_ui(session, &account, options, &rso_note)
}

pub fn logout_account(confirmed: bool) -> Result<LogoutOutcome> {
    if !confirmed {
        return Err(Error::ConfirmationRequired);
    }
    let client = ensure_riot_client(false)?;
    rso::logout(&client)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeSurface {
        username: std::cell::RefCell<String>,
        password: std::cell::RefCell<String>,
        focused: std::cell::Cell<Option<Field>>,
        fail_first_unicode: std::cell::Cell<bool>,
        submitted: std::cell::Cell<bool>,
        aborted: std::cell::Cell<bool>,
        typed_methods: std::cell::RefCell<Vec<TypingMethod>>,
    }

    impl flow::LoginSurface for FakeSurface {
        fn focus_window(&self) -> Result<()> {
            Ok(())
        }
        fn dismiss_modal(&self) -> Result<bool> {
            Ok(false)
        }
        fn has_login_fields(&self) -> Result<bool> {
            Ok(true)
        }
        fn focus(&self, field: Field) -> Result<()> {
            self.focused.set(Some(field));
            Ok(())
        }
        fn focused(&self, field: Field) -> Result<bool> {
            Ok(self.focused.get() == Some(field))
        }
        fn type_text(&self, field: Field, text: &str, method: TypingMethod) -> Result<()> {
            self.typed_methods.borrow_mut().push(method);
            match field {
                Field::Username => {
                    if self.fail_first_unicode.get() && method == TypingMethod::Unicode {
                        self.username.borrow_mut().clear();
                        return Ok(());
                    }
                    *self.username.borrow_mut() = text.to_owned();
                }
                Field::Password => *self.password.borrow_mut() = text.to_owned(),
            }
            Ok(())
        }
        fn username_value(&self) -> Result<String> {
            Ok(self.username.borrow().clone())
        }
        fn password_len(&self) -> Result<usize> {
            Ok(self.password.borrow().chars().count())
        }
        fn submit(&self) -> Result<()> {
            self.submitted.set(true);
            Ok(())
        }
        fn authenticated(&self, _timeout: Duration) -> Result<bool> {
            Ok(self.submitted.get() && !self.username.borrow().is_empty())
        }
        fn aborted(&self) -> bool {
            self.aborted.get()
        }
    }

    fn options() -> LoginOptions {
        LoginOptions {
            panic_hotkey: false,
            ..LoginOptions::default()
        }
    }

    #[test]
    fn happy_path_types_and_submits() {
        let surface = FakeSurface::default();
        let report =
            flow::perform(&surface, "user@example.invalid", "Senha!123", &options()).unwrap();
        assert!(report.authenticated);
        assert_eq!(surface.username.borrow().as_str(), "user@example.invalid");
        assert!(surface.submitted.get());
    }

    #[test]
    fn dry_run_never_types() {
        let surface = FakeSurface::default();
        let mut opts = options();
        opts.dry_run = true;
        let report = flow::perform(&surface, "user@example.invalid", "Senha!123", &opts).unwrap();
        assert!(report.dry_run);
        assert!(surface.typed_methods.borrow().is_empty());
        assert!(surface.username.borrow().is_empty());
    }

    #[test]
    fn unicode_mismatch_falls_back_to_scancode() {
        let surface = FakeSurface::default();
        surface.fail_first_unicode.set(true);
        flow::perform(&surface, "user@example.invalid", "Abc123", &options()).unwrap();
        assert_eq!(
            surface.typed_methods.borrow().as_slice(),
            &[
                TypingMethod::Unicode,
                TypingMethod::Scancode,
                TypingMethod::Unicode
            ]
        );
    }

    #[test]
    fn clipboard_is_not_used_unless_allowed() {
        let surface = FakeSurface::default();
        surface.fail_first_unicode.set(true);
        let mut opts = options();
        opts.allow_clipboard_fallback = false;
        // Scancode fixes it, so clipboard must not appear.
        flow::perform(&surface, "user@example.invalid", "Abc123", &opts).unwrap();
        assert!(!surface
            .typed_methods
            .borrow()
            .contains(&TypingMethod::Clipboard));
    }

    #[test]
    fn cancellation_stops_before_typing() {
        let surface = FakeSurface::default();
        surface.aborted.set(true);
        assert!(matches!(
            flow::perform(&surface, "user@example.invalid", "x", &options()),
            Err(Error::Cancelled)
        ));
        assert!(surface.typed_methods.borrow().is_empty());
    }

    #[test]
    fn backend_parser_is_strict() {
        assert_eq!("auto".parse::<LoginBackend>().unwrap(), LoginBackend::Auto);
        assert!("nope".parse::<LoginBackend>().is_err());
    }
}
