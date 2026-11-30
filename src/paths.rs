use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::{Error, Result};

pub const APP_QUALIFIER: &str = "com";
pub const APP_ORGANIZATION: &str = "RiftVault";
pub const APP_APPLICATION: &str = "RiftVault";

fn project_dirs() -> Result<ProjectDirs> {
    ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_APPLICATION)
        .ok_or(Error::Invalid("não foi possível resolver a pasta de dados"))
}

pub fn data_dir() -> Result<PathBuf> {
    // Override explícito para testes de integração e execução portátil.
    // Sem ele, o caminho vem das pastas conhecidas do Windows.
    if let Some(dir) = std::env::var_os("RIFTVault_DATA_DIR") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    let dir = project_dirs()?.data_local_dir().to_path_buf();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn config_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("RIFTVault_CONFIG_DIR") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    let dir = project_dirs()?.config_local_dir().to_path_buf();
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
    if let Ok(dir) = std::env::var("RIFTVault_LEAGUE_DIR") {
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
