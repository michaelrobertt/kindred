use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::{Error, Result};

pub const APP_QUALIFIER: &str = "com";
pub const APP_ORGANIZATION: &str = "KINDRED";
pub const APP_APPLICATION: &str = "KINDRED";

const LEGACY_ORGANIZATION: &str = "RiftVault";
const LEGACY_APPLICATION: &str = "RiftVault";

fn project_dirs_for(organization: &str, application: &str) -> Result<ProjectDirs> {
    ProjectDirs::from(APP_QUALIFIER, organization, application)
        .ok_or(Error::Invalid("não foi possível resolver a pasta de dados"))
}

fn project_dirs() -> Result<ProjectDirs> {
    project_dirs_for(APP_ORGANIZATION, APP_APPLICATION)
}

fn legacy_project_dirs() -> Result<ProjectDirs> {
    project_dirs_for(LEGACY_ORGANIZATION, LEGACY_APPLICATION)
}

/// Raiz gravável fora da pasta de instalação: o desinstalador remove apenas
/// o diretório do app, nunca os dados do usuário.
fn app_root() -> Result<PathBuf> {
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(local).join("KINDRED Data"));
    }
    Ok(project_dirs()?.data_local_dir().join("KINDRED Data"))
}

fn env_dir(primary: &str, legacy: &str) -> Option<PathBuf> {
    std::env::var_os(primary)
        .or_else(|| std::env::var_os(legacy))
        .map(PathBuf::from)
}

/// Copia arquivos que ainda não existem no destino, preservando o que já está lá.
fn copy_missing(from: &Path, to: &Path) -> Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_missing(&source, &target)?;
        } else if kind.is_file() && !target.exists() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

/// Migra uma única vez os dados da pasta antiga para a pasta KINDRED.
fn migrate_if_needed(primary: &Path, legacy: &Path, marker: &str) -> Result<()> {
    if primary.join(marker).exists() || !legacy.join(marker).exists() {
        return Ok(());
    }
    copy_missing(legacy, primary)?;
    Ok(())
}

pub fn data_dir() -> Result<PathBuf> {
    // Override explícito para testes de integração e execução portátil.
    // Sem ele, o caminho vem das pastas conhecidas do Windows.
    if let Some(dir) = env_dir("KINDRED_DATA_DIR", "RIFTVault_DATA_DIR") {
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    let dir = app_root()?.join("data");
    let legacy = legacy_project_dirs()?.data_local_dir().to_path_buf();
    migrate_if_needed(&dir, &legacy, "vault.json")?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = env_dir("KINDRED_CONFIG_DIR", "RIFTVault_CONFIG_DIR") {
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    let dir = app_root()?.join("config");
    let legacy = legacy_project_dirs()?.config_local_dir().to_path_buf();
    migrate_if_needed(&dir, &legacy, "remember.bin")?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn default_vault_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("vault.json"))
}

pub fn backup_path(vault: &Path) -> PathBuf {
    vault.with_extension("json.backup")
}

pub fn older_backup_path(vault: &Path, index: u32) -> PathBuf {
    vault.with_extension(format!("json.backup.{index}"))
}

pub fn remember_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("remember.bin"))
}

pub fn league_dir() -> Option<PathBuf> {
    if let Ok(dir) =
        std::env::var("KINDRED_LEAGUE_DIR").or_else(|_| std::env::var("RIFTVault_LEAGUE_DIR"))
    {
        let path = PathBuf::from(dir);
        if path.join("lockfile").exists() {
            return Some(path);
        }
    }
    let candidates = [
        PathBuf::from(r"C:\Riot Games\League of Legends"),
        PathBuf::from(r"C:\Program Files\Riot Games\League of Legends"),
    ];
    candidates.into_iter().find(|p| p.join("lockfile").exists())
}

pub fn riot_lockfile() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let path = PathBuf::from(local)
        .join("Riot Games")
        .join("Riot Client")
        .join("Config")
        .join("lockfile");
    path.exists().then_some(path)
}

pub fn riot_client_exe() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe"),
        PathBuf::from(r"C:\Program Files\Riot Games\Riot Client\RiotClientServices.exe"),
    ];
    candidates.into_iter().find(|p| p.exists())
}
