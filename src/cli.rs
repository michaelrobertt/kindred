use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use serde_json::{json, Value};
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::lcu::{detect_league, detect_riot};
use crate::login::{self, LoginBackend, LoginOptions};
use crate::model::{Account, DataSource, Provenanced, Settings};
use crate::paths;
use crate::platform;
use crate::service;
use crate::vault::session::VaultSession;
use crate::vault::storage::{read_envelope, Vault};

#[derive(Parser)]
#[command(
    name = "kindred",
    version,
    about = "Companheiro local de perfil, contas e automacao para League of Legends",
    propagate_version = true
)]
pub struct Cli {
    /// Caminho alternativo dos dados locais.
    #[arg(long, global = true, value_name = "ARQUIVO")]
    vault: Option<PathBuf>,
    /// Lê a senha mestra de uma linha da entrada padrão (scripts).
    #[arg(long, global = true)]
    master_stdin: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Cria uma base local nova.
    Init {
        /// Sem senha mestra: a chave é selada pelo DPAPI deste usuário Windows.
        #[arg(long)]
        device: bool,
    },
    /// Adiciona uma conta.
    Add {
        #[arg(long)]
        label: Option<String>,
        /// Usuário Riot (o login), não o email.
        #[arg(long)]
        email: String,
        #[arg(long)]
        server: Option<String>,
        /// Lê a senha da conta da entrada padrão em vez de perguntar.
        #[arg(long)]
        password_stdin: bool,
    },
    /// Edita rótulo, usuário Riot, servidor, notas ou tags.
    Edit {
        selector: String,
        #[arg(long)]
        label: Option<String>,
        #[arg(long)]
        email: Option<String>,
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        tags: Option<String>,
    },
    /// Lista contas sem revelar senhas.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Mostra uma conta sem revelar a senha.
    Show {
        selector: String,
        #[arg(long)]
        json: bool,
        /// Revela o usuário Riot completo em vez de mascará-lo.
        #[arg(long)]
        reveal_email: bool,
    },
    /// Define uma nova senha para a conta, com confirmação.
    SetPassword { selector: String },
    /// Remove uma conta (exige --yes).
    Remove {
        selector: String,
        #[arg(long)]
        yes: bool,
    },
    /// Copia a senha para o clipboard com limpeza automática.
    Pass {
        selector: String,
        /// Imprime no stdout (explícito; não usa clipboard).
        #[arg(long)]
        stdout: bool,
    },
    /// Sincroniza dados de uma conta pela LCU local.
    Sync {
        selector: Option<String>,
        /// Vincula a identidade (PUUID) na primeira sincronização.
        #[arg(long)]
        bind: bool,
    },
    /// Faz login no Riot Client (RSO quando possível, UI como fallback).
    Login {
        selector: String,
        #[arg(long, default_value = "auto", value_name = "auto|rso|ui")]
        backend: String,
        #[arg(long)]
        dry_run: bool,
        /// Permite colar a senha via clipboard se a digitação falhar.
        #[arg(long)]
        allow_clipboard: bool,
        /// Não registra o atalho global de pânico.
        #[arg(long)]
        no_panic_hotkey: bool,
    },
    /// Encerra a sessão RSO local (exige --yes).
    Logout {
        #[arg(long)]
        yes: bool,
    },
    /// Abre o Riot Client ou o League of Legends.
    Launch {
        #[arg(value_enum)]
        target: LaunchTarget,
    },
    /// Exporta JSON/CSV; segredos exigem --include-secrets --yes.
    Export {
        path: PathBuf,
        #[arg(long)]
        csv: bool,
        #[arg(long)]
        include_secrets: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Importa JSON/CSV mesclando por usuário Riot.
    Import {
        path: PathBuf,
        #[arg(long)]
        csv: bool,
        #[arg(long)]
        replace: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Copia a base cifrada para um arquivo datado.
    Backup,
    /// Restaura o principal a partir do backup válido mais recente (exige --yes).
    Recover {
        #[arg(long)]
        yes: bool,
    },
    /// Diagnóstico local, sem abrir a base.
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Mostra ou altera ajustes.
    Settings {
        #[arg(long = "set", value_name = "CHAVE=VALOR")]
        set: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(hide = true, name = "__clipboard-clear")]
    ClipboardClear { sequence: u32, seconds: u64 },
}

#[derive(Clone, Copy, ValueEnum)]
enum LaunchTarget {
    Riot,
    League,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match &cli.command {
        Commands::Init { device } => cmd_init(&cli, *device),
        Commands::Add {
            label,
            email,
            server,
            password_stdin,
        } => cmd_add(
            &cli,
            label.as_deref(),
            email,
            server.as_deref(),
            *password_stdin,
        ),
        Commands::Edit {
            selector,
            label,
            email,
            server,
            notes,
            tags,
        } => cmd_edit(
            &cli,
            selector,
            label.as_deref(),
            email.as_deref(),
            server.as_deref(),
            notes.as_deref(),
            tags.as_deref(),
        ),
        Commands::List { json } => cmd_list(&cli, *json),
        Commands::Show {
            selector,
            json,
            reveal_email,
        } => cmd_show(&cli, selector, *json, *reveal_email),
        Commands::Remove { selector, yes } => cmd_remove(&cli, selector, *yes),
        Commands::Pass { selector, stdout } => cmd_pass(&cli, selector, *stdout),
        Commands::SetPassword { selector } => cmd_set_password(&cli, selector),
        Commands::Sync { selector, bind } => cmd_sync(&cli, selector.as_deref(), *bind),
        Commands::Login {
            selector,
            backend,
            dry_run,
            allow_clipboard,
            no_panic_hotkey,
        } => cmd_login(
            &cli,
            selector,
            backend,
            *dry_run,
            *allow_clipboard,
            *no_panic_hotkey,
        ),
        Commands::Logout { yes } => cmd_logout(*yes),
        Commands::Launch { target } => cmd_launch(*target),
        Commands::Export {
            path,
            csv,
            include_secrets,
            yes,
        } => cmd_export(&cli, path, *csv, *include_secrets, *yes),
        Commands::Import {
            path,
            csv,
            replace,
            yes,
        } => cmd_import(&cli, path, *csv, *replace, *yes),
        Commands::Backup => cmd_backup(&cli),
        Commands::Recover { yes } => cmd_recover(&cli, *yes),
        Commands::Doctor { json } => cmd_doctor(*json),
        Commands::Settings { set, json } => cmd_settings(&cli, set, *json),
        Commands::ClipboardClear { sequence, seconds } => {
            clipboard_clear_child(*sequence, *seconds)
        }
    }
}

fn vault_path(cli: &Cli) -> Result<PathBuf> {
    match &cli.vault {
        Some(path) => Ok(path.clone()),
        None => paths::default_vault_path(),
    }
}

fn read_master(master_stdin: bool) -> Result<Zeroizing<String>> {
    let password = if master_stdin {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        trim_newline(&mut line);
        line
    } else {
        rpassword::prompt_password("Senha mestra: ").map_err(Error::Io)?
    };
    if password.is_empty() {
        return Err(Error::Invalid("senha mestra vazia"));
    }
    Ok(Zeroizing::new(password))
}

fn prompt_new_master() -> Result<Zeroizing<String>> {
    let first = rpassword::prompt_password("Nova senha mestra: ").map_err(Error::Io)?;
    if first.is_empty() {
        return Err(Error::Invalid("senha mestra vazia"));
    }
    let second = rpassword::prompt_password("Confirme a senha mestra: ").map_err(Error::Io)?;
    if first != second {
        return Err(Error::Invalid("as senhas mestras não coincidem"));
    }
    Ok(Zeroizing::new(first))
}

fn open_session(cli: &Cli) -> Result<VaultSession> {
    let path = vault_path(cli)?;
    if !path.exists() {
        return Err(Error::Invalid(
            "dados locais não encontrados; rode: riftvault init",
        ));
    }
    // Uma base local de dispositivo não tem senha mestra. Pedir senha nela trava
    // scripts e usuários diante de um prompt que nunca poderá ser satisfeito.
    let device = read_envelope(&path)?.key_wrap.is_some();
    let mut session = VaultSession::new(path);
    if device {
        session.unlock_device()?;
    } else {
        let password = read_master(cli.master_stdin)?;
        session.unlock(&password)?;
    }
    let minutes = session.payload()?.settings.auto_lock_minutes;
    session.set_timeout_minutes(minutes);
    Ok(session)
}

fn cmd_init(cli: &Cli, device: bool) -> Result<()> {
    let path = vault_path(cli)?;
    if path.exists() {
        return Err(Error::Invalid(
            "os dados locais já existem; use os outros comandos",
        ));
    }
    let mut session = VaultSession::new(path.clone());
    if device {
        session.create_device()?;
        println!(
            "dados locais criados (chave do dispositivo): {}",
            path.parent().unwrap_or(path.as_path()).display()
        );
        return Ok(());
    }
    let password = if cli.master_stdin {
        read_master(true)?
    } else {
        prompt_new_master()?
    };
    session.create(&password)?;
    println!(
        "dados locais criados: {}",
        path.parent().unwrap_or(path.as_path()).display()
    );
    Ok(())
}

fn cmd_recover(cli: &Cli, yes: bool) -> Result<()> {
    if !yes {
        return Err(Error::ConfirmationRequired);
    }
    let path = vault_path(cli)?;
    if !path.exists() {
        return Err(Error::Invalid(
            "dados locais não encontrados; rode: riftvault init",
        ));
    }
    let needs_password = Vault::any_requires_password(&path)?;
    let password = if needs_password {
        Some(read_master(cli.master_stdin)?)
    } else {
        None
    };
    let (session, source) = Vault::recover(&path, password.as_ref().map(|value| value.as_str()))?;
    println!(
        "dados locais recuperados de {}",
        source.parent().unwrap_or(source.as_path()).display()
    );
    println!("contas: {}", session.payload().accounts.len());
    Ok(())
}

fn cmd_add(
    cli: &Cli,
    label: Option<&str>,
    email: &str,
    server: Option<&str>,
    password_stdin: bool,
) -> Result<()> {
    let mut session = open_session(cli)?;
    let password = if password_stdin {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        trim_newline(&mut line);
        Zeroizing::new(line)
    } else {
        let first = rpassword::prompt_password("Senha da conta: ").map_err(Error::Io)?;
        if first.is_empty() {
            return Err(Error::Invalid("senha da conta vazia"));
        }
        let second =
            rpassword::prompt_password("Confirme a senha da conta: ").map_err(Error::Io)?;
        if first != second {
            return Err(Error::Invalid("as senhas da conta não coincidem"));
        }
        Zeroizing::new(first)
    };
    let label = label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            email
                .split_once('@')
                .map(|(local, _)| local)
                .unwrap_or("Conta")
        });
    let id = service::add_account(&mut session, label, email, &password)?;
    if let Some(server) = server {
        session.mutate(|payload| {
            if let Some(account) = payload.accounts.iter_mut().find(|a| a.id == id) {
                account.server = Some(Provenanced::manual(server.to_owned()));
            }
        })?;
        session.save()?;
    }
    println!("conta adicionada: {id}");
    Ok(())
}

fn cmd_edit(
    cli: &Cli,
    selector: &str,
    label: Option<&str>,
    email: Option<&str>,
    server: Option<&str>,
    notes: Option<&str>,
    tags: Option<&str>,
) -> Result<()> {
    let mut session = open_session(cli)?;
    let tags: Option<Vec<String>> = tags.map(|value| {
        value
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_owned)
            .collect()
    });
    service::update_account(
        &mut session,
        selector,
        label,
        email,
        server,
        notes,
        tags.as_deref(),
    )?;
    println!("conta atualizada");
    Ok(())
}

fn cmd_set_password(cli: &Cli, selector: &str) -> Result<()> {
    let mut session = open_session(cli)?;
    let first = rpassword::prompt_password("Nova senha da conta: ").map_err(Error::Io)?;
    if first.is_empty() {
        return Err(Error::Invalid("senha da conta vazia"));
    }
    let second = rpassword::prompt_password("Confirme a nova senha: ").map_err(Error::Io)?;
    if first != second {
        return Err(Error::Invalid("as senhas da conta não coincidem"));
    }
    service::set_password(&mut session, selector, &first)?;
    println!("senha atualizada");
    Ok(())
}

fn cmd_list(cli: &Cli, as_json: bool) -> Result<()> {
    let session = open_session(cli)?;
    let accounts = session.accounts()?;
    if as_json {
        let rows: Vec<Value> = accounts.iter().map(account_json).collect();
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(());
    }
    if accounts.is_empty() {
        println!("nenhuma conta cadastrada");
        return Ok(());
    }
    println!(
        "{:<36}  {:<20}  {:<12}  {:<6}  {:<28}",
        "ID", "NOME", "EMAIL", "NÍVEL", "SOLO"
    );
    for account in accounts {
        println!(
            "{:<36}  {:<20}  {:<12}  {:<6}  {:<28}",
            account.id,
            truncate(account.display_name(), 20),
            truncate(&service::mask_email(&account.email), 12),
            account
                .level
                .as_ref()
                .map(|l| l.value.to_string())
                .unwrap_or_else(|| "desconhecido".to_owned()),
            truncate(&rank_label(account.solo.as_ref()), 28),
        );
    }
    Ok(())
}

fn cmd_show(cli: &Cli, selector: &str, as_json: bool, reveal_email: bool) -> Result<()> {
    let session = open_session(cli)?;
    let account = service::find_account(session.accounts()?, selector)?;
    if as_json {
        let mut value = account_json(account);
        value["email"] = json!(if reveal_email {
            account.email.clone()
        } else {
            service::mask_email(&account.email)
        });
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    let email = if reveal_email {
        account.email.clone()
    } else {
        service::mask_email(&account.email)
    };
    println!("Conta: {}", account.label);
    println!("ID: {}", account.id);
    println!("Usuário: {email}");
    println!("Riot ID: {}", provenanced_label(account.riot_id.as_ref()));
    println!("Servidor: {}", provenanced_label(account.server.as_ref()));
    println!("Nível: {}", level_label(account));
    println!("Solo: {}", rank_label(account.solo.as_ref()));
    println!("Flex: {}", rank_label(account.flex.as_ref()));
    println!(
        "Tags: {}",
        if account.tags.is_empty() {
            "-".to_owned()
        } else {
            account.tags.join(", ")
        }
    );
    if !account.notes.trim().is_empty() {
        println!("Notas: {}", account.notes);
    }
    println!("Criada: {}", account.created_at.to_rfc3339());
    println!("Atualizada: {}", account.updated_at.to_rfc3339());
    println!(
        "Último login: {}",
        optional_time(account.last_login_at.as_ref())
    );
    println!(
        "Último sync: {}",
        optional_time(account.last_sync_at.as_ref())
    );
    Ok(())
}

fn cmd_remove(cli: &Cli, selector: &str, yes: bool) -> Result<()> {
    if !yes {
        return Err(Error::ConfirmationRequired);
    }
    let mut session = open_session(cli)?;
    service::remove_account(&mut session, selector)?;
    println!("conta removida");
    Ok(())
}

fn cmd_pass(cli: &Cli, selector: &str, stdout: bool) -> Result<()> {
    let session = open_session(cli)?;
    let account = service::find_account(session.accounts()?, selector)?;
    if account.password.is_empty() {
        return Err(Error::Invalid(
            "esta conta não tem senha salva; defina uma senha antes de copiar",
        ));
    }
    if stdout {
        println!("{}", account.password.expose());
        return Ok(());
    }
    let seconds = session.payload()?.settings.clipboard_clear_seconds;
    copy_with_clear(account.password.expose(), seconds)?;
    if seconds == 0 {
        println!("senha copiada; limpeza automática desativada (clipboard_clear_seconds=0)");
    } else {
        println!("senha copiada; será limpa em {seconds}s se o clipboard não mudar");
    }
    Ok(())
}

fn cmd_sync(cli: &Cli, selector: Option<&str>, bind: bool) -> Result<()> {
    let mut session = open_session(cli)?;
    let selector = single_selector(&session, selector)?;
    let report = service::sync_account(&mut session, &selector, bind)?;
    if report.identity_bound {
        println!("identidade vinculada ao PUUID desta conta");
    }
    println!(
        "sync: riot_id={} server={} level={} solo={} flex={}",
        report.riot_id, report.server, report.level, report.solo, report.flex
    );
    Ok(())
}

fn cmd_login(
    cli: &Cli,
    selector: &str,
    backend: &str,
    dry_run: bool,
    allow_clipboard: bool,
    no_panic_hotkey: bool,
) -> Result<()> {
    let backend: LoginBackend = backend.parse()?;
    let mut session = open_session(cli)?;
    let settings = session.payload()?.settings.clone();
    let options = LoginOptions {
        backend,
        dry_run,
        allow_clipboard_fallback: allow_clipboard || settings.allow_clipboard_fallback,
        panic_hotkey: !no_panic_hotkey,
    };
    let report = login::login_account(&mut session, selector, &options)?;
    println!("backend: {}", report.backend);
    println!("autenticado: {}", report.authenticated);
    if report.needs_interaction {
        println!("interação necessária: {}", report.note);
    } else {
        println!("{}", report.note);
    }
    Ok(())
}

fn cmd_logout(yes: bool) -> Result<()> {
    if !yes {
        return Err(Error::ConfirmationRequired);
    }
    let outcome = login::logout_account(true)?;
    println!(
        "logout: authorization_revoked={} session_destroyed={}",
        outcome.authorization_revoked, outcome.session_destroyed
    );
    Ok(())
}

fn cmd_launch(target: LaunchTarget) -> Result<()> {
    match target {
        LaunchTarget::Riot => service::launch_riot(),
        LaunchTarget::League => service::launch_league(),
    }?;
    println!("processo iniciado");
    Ok(())
}

fn cmd_export(cli: &Cli, path: &Path, csv: bool, include_secrets: bool, yes: bool) -> Result<()> {
    if include_secrets && !yes {
        return Err(Error::ExportRefused);
    }
    if path.exists() && !yes {
        return Err(Error::ExportRefused);
    }
    let session = open_session(cli)?;
    service::export_file(&session, path, csv, include_secrets)?;
    println!("exportado: {}", path.display());
    Ok(())
}

fn cmd_import(cli: &Cli, path: &Path, csv: bool, replace: bool, yes: bool) -> Result<()> {
    if replace && !yes {
        return Err(Error::ConfirmationRequired);
    }
    if !path.exists() {
        return Err(Error::Invalid("arquivo de importação não encontrado"));
    }
    let mut session = open_session(cli)?;
    let summary = service::import_file(&mut session, path, csv, replace)?;
    println!(
        "importação: {} adicionadas, {} atualizadas, {} ignoradas",
        summary.added, summary.updated, summary.skipped
    );
    Ok(())
}

fn cmd_backup(cli: &Cli) -> Result<()> {
    let vault = vault_path(cli)?;
    if !vault.exists() {
        return Err(Error::Invalid("dados locais não encontrados"));
    }
    let dir = paths::data_dir()?.join("backups");
    std::fs::create_dir_all(&dir)?;
    let name = format!("riftvault-{}.json", Utc::now().format("%Y%m%dT%H%M%SZ"));
    let target = dir.join(name);
    std::fs::copy(&vault, &target)?;
    platform::restrict_file(&target)?;
    println!("backup: {}", target.display());
    Ok(())
}

fn cmd_doctor(as_json: bool) -> Result<()> {
    let vault = paths::default_vault_path()?;
    let data_dir = paths::data_dir()?;
    let league = paths::league_dir();
    let riot_exe = paths::riot_client_exe();
    let riot_lock = paths::riot_lockfile();
    let remember = paths::remember_path()?;
    let league_detect = detect_league(Duration::from_millis(800));
    let riot_detect = detect_riot(Duration::from_millis(800));
    let league_status = match &league_detect {
        Ok((lock, _)) => format!("conectado (pid {}, porta {})", lock.pid, lock.port),
        Err(error) => format!("indisponível: {error}"),
    };
    let riot_status = match &riot_detect {
        Ok((lock, _)) => format!("conectado (pid {}, porta {})", lock.pid, lock.port),
        Err(error) => format!("indisponível: {error}"),
    };
    let value = json!({
        "versao": env!("CARGO_PKG_VERSION"),
        "arquitetura": std::env::consts::ARCH,
        "dados": { "pasta": data_dir.display().to_string(), "existe": vault.exists() },
        "league_dir": league.as_ref().map(|p| p.display().to_string()),
        "riot_client": riot_exe.as_ref().map(|p| p.display().to_string()),
        "riot_lockfile": riot_lock.as_ref().map(|p| p.display().to_string()),
        "league": league_status,
        "riot": riot_status,
        "remember_device": remember.exists(),
        "backup": paths::backup_path(&vault).exists(),
    });
    if as_json {
        println!("{}", serde_json::to_string_pretty(&value)?);
    } else {
        println!("KINDRED {}", env!("CARGO_PKG_VERSION"));
        println!(
            "dados locais: {} ({})",
            data_dir.display(),
            if vault.exists() { "existe" } else { "ausente" }
        );
        println!("League: {league_status}");
        println!("Riot LCU: {riot_status}");
        println!(
            "Riot Client: {}",
            riot_exe
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "não encontrado".to_owned())
        );
        println!(
            "remember-device: {}",
            if remember.exists() {
                "configurado"
            } else {
                "desligado"
            }
        );
        println!(
            "backup: {}",
            if paths::backup_path(&vault).exists() {
                "presente"
            } else {
                "ausente"
            }
        );
    }
    Ok(())
}

fn cmd_settings(cli: &Cli, changes: &[String], as_json: bool) -> Result<()> {
    let mut session = open_session(cli)?;
    let mut settings = session.payload()?.settings.clone();
    for change in changes {
        apply_setting(&mut settings, change)?;
    }
    if !changes.is_empty() {
        service::update_settings(&mut session, settings.clone())?;
        session.set_timeout_minutes(settings.auto_lock_minutes);
    }
    if as_json {
        println!("{}", serde_json::to_string_pretty(&settings)?);
    } else {
        println!("auto_lock_minutes = {}", settings.auto_lock_minutes);
        println!(
            "clipboard_clear_seconds = {}",
            settings.clipboard_clear_seconds
        );
        println!("lcu_poll_seconds = {}", settings.lcu_poll_seconds);
        println!("confirm_before_login = {}", settings.confirm_before_login);
        println!(
            "allow_clipboard_fallback = {}",
            settings.allow_clipboard_fallback
        );
        println!("remember_device = {}", settings.remember_device);
    }
    Ok(())
}

fn apply_setting(settings: &mut Settings, change: &str) -> Result<()> {
    let (key, value) = change
        .split_once('=')
        .ok_or(Error::Invalid("use CHAVE=VALOR em --set"))?;
    match key.trim() {
        "auto_lock_minutes" => {
            let n: u64 = value
                .parse()
                .map_err(|_| Error::Invalid("valor numérico inválido"))?;
            if !(1..=240).contains(&n) {
                return Err(Error::Invalid("auto_lock_minutes deve ficar entre 1 e 240"));
            }
            settings.auto_lock_minutes = n;
        }
        "clipboard_clear_seconds" => {
            let n: u64 = value
                .parse()
                .map_err(|_| Error::Invalid("valor numérico inválido"))?;
            if n > 600 {
                return Err(Error::Invalid("clipboard_clear_seconds máximo é 600"));
            }
            settings.clipboard_clear_seconds = n;
        }
        "lcu_poll_seconds" => {
            let n: u64 = value
                .parse()
                .map_err(|_| Error::Invalid("valor numérico inválido"))?;
            if !(5..=300).contains(&n) {
                return Err(Error::Invalid("lcu_poll_seconds deve ficar entre 5 e 300"));
            }
            settings.lcu_poll_seconds = n;
        }
        "confirm_before_login" => settings.confirm_before_login = parse_bool(value)?,
        "allow_clipboard_fallback" => settings.allow_clipboard_fallback = parse_bool(value)?,
        "remember_device" => settings.remember_device = parse_bool(value)?,
        _ => return Err(Error::Invalid("chave de ajuste desconhecida")),
    }
    Ok(())
}

fn parse_bool(value: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "sim" => Ok(true),
        "false" | "0" | "nao" | "não" => Ok(false),
        _ => Err(Error::Invalid("valor booleano inválido (true/false)")),
    }
}

fn single_selector(session: &VaultSession, selector: Option<&str>) -> Result<String> {
    if let Some(selector) = selector {
        return Ok(selector.to_owned());
    }
    let accounts = session.accounts()?;
    match accounts {
        [account] => Ok(account.id.to_string()),
        [] => Err(Error::AccountNotFound),
        _ => Err(Error::Invalid("várias contas; informe o seletor")),
    }
}

fn account_json(account: &Account) -> Value {
    json!({
        "id": account.id,
        "label": account.label,
        "email": service::mask_email(&account.email),
        "riot_id": account.riot_id.as_ref().map(provenanced_json),
        "server": account.server.as_ref().map(provenanced_json),
        "level": account.level.as_ref().map(provenanced_json),
        "solo": account.solo.as_ref().map(provenanced_json),
        "flex": account.flex.as_ref().map(provenanced_json),
        "tags": account.tags,
        "last_login_at": account.last_login_at,
        "last_sync_at": account.last_sync_at,
    })
}

fn provenanced_json<T: serde::Serialize>(value: &Provenanced<T>) -> Value {
    json!({
        "value": value.value,
        "source": source_label(value.source),
        "captured_at": value.captured_at,
        "client_version": value.client_version,
        "confidence": format!("{:?}", value.confidence),
        "age": value.age_label(),
    })
}

fn source_label(source: DataSource) -> &'static str {
    match source {
        DataSource::Lcu => "LCU",
        DataSource::Manual => "manual",
        DataSource::Import => "importado",
        DataSource::Unknown => "desconhecido",
    }
}

fn provenanced_label<T: std::fmt::Display>(value: Option<&Provenanced<T>>) -> String {
    match value {
        Some(value) => format!(
            "{} ({}, {})",
            value.value,
            source_label(value.source),
            value.age_label()
        ),
        None => "desconhecido".to_owned(),
    }
}

fn rank_label(rank: Option<&Provenanced<crate::model::Rank>>) -> String {
    match rank {
        Some(rank) => format!(
            "{} ({}, {})",
            rank.value.display(),
            source_label(rank.source),
            rank.age_label()
        ),
        None => "desconhecido".to_owned(),
    }
}

fn level_label(account: &Account) -> String {
    match &account.level {
        Some(level) => format!(
            "{} ({}, {})",
            level.value,
            source_label(level.source),
            level.age_label()
        ),
        None => "desconhecido".to_owned(),
    }
}

fn optional_time(value: Option<&chrono::DateTime<Utc>>) -> String {
    value
        .map(|v| v.to_rfc3339())
        .unwrap_or_else(|| "nunca".to_owned())
}

fn truncate(value: &str, width: usize) -> String {
    if value.chars().count() <= width {
        value.to_owned()
    } else {
        let mut out: String = value.chars().take(width.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn trim_newline(value: &mut String) {
    while value.ends_with('\n') || value.ends_with('\r') {
        value.pop();
    }
}

fn copy_with_clear(secret: &str, seconds: u64) -> Result<()> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|_| Error::Automation("clipboard indisponível"))?;
    clipboard
        .set_text(secret.to_owned())
        .map_err(|_| Error::Automation("não foi possível copiar para o clipboard"))?;
    drop(clipboard);
    #[cfg(windows)]
    if seconds > 0 {
        sleep(Duration::from_millis(40));
        let sequence =
            unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        spawn_clipboard_clear(sequence, seconds)?;
    }
    #[cfg(not(windows))]
    let _ = seconds;
    Ok(())
}

#[cfg(windows)]
fn spawn_clipboard_clear(sequence: u32, seconds: u64) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;

    let exe = std::env::current_exe()?;
    Command::new(exe)
        .args([
            "__clipboard-clear",
            &sequence.to_string(),
            &seconds.to_string(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(Error::Io)?;
    Ok(())
}

#[cfg(windows)]
fn clipboard_clear_child(sequence: u32, seconds: u64) -> Result<()> {
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
    };

    sleep(Duration::from_secs(seconds));
    if unsafe { GetClipboardSequenceNumber() } != sequence {
        return Ok(());
    }
    unsafe {
        OpenClipboard(None).map_err(|_| Error::Automation("clipboard ocupado"))?;
        let result =
            EmptyClipboard().map_err(|_| Error::Automation("não foi possível limpar o clipboard"));
        let _ = CloseClipboard();
        result?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn clipboard_clear_child(_sequence: u32, _seconds: u64) -> Result<()> {
    Ok(())
}
