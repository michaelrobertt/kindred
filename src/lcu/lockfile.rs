use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::SecretString;

#[derive(Clone)]
pub struct Lockfile {
    pub process_name: String,
    pub pid: u32,
    pub port: u16,
    pub password: SecretString,
    pub protocol: String,
}

impl std::fmt::Debug for Lockfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lockfile")
            .field("process_name", &self.process_name)
            .field("pid", &self.pid)
            .field("port", &self.port)
            .field("password", &"<redacted>")
            .field("protocol", &self.protocol)
            .finish()
    }
}

impl Lockfile {
    pub fn parse(raw: &str) -> Result<Self> {
        let raw = raw.trim();
        if raw.is_empty() || raw.len() > 512 {
            return Err(Error::Lockfile);
        }
        let mut parts = raw.split(':');
        let process_name = parts.next().ok_or(Error::Lockfile)?;
        let pid = parts.next().ok_or(Error::Lockfile)?;
        let port = parts.next().ok_or(Error::Lockfile)?;
        let password = parts.next().ok_or(Error::Lockfile)?;
        let protocol = parts.next().ok_or(Error::Lockfile)?;
        if parts.next().is_some() {
            return Err(Error::Lockfile);
        }
        if !matches!(process_name, "LeagueClient" | "Riot Client") {
            return Err(Error::Lockfile);
        }
        let pid: u32 = pid.parse().map_err(|_| Error::Lockfile)?;
        let port: u16 = port.parse().map_err(|_| Error::Lockfile)?;
        if pid == 0 || port == 0 || password.is_empty() || password.len() > 128 {
            return Err(Error::Lockfile);
        }
        if password
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(Error::Lockfile);
        }
        if protocol != "https" {
            return Err(Error::Lockfile);
        }
        Ok(Self {
            process_name: process_name.to_owned(),
            pid,
            port,
            password: SecretString::new(password.to_owned()),
            protocol: protocol.to_owned(),
        })
    }

    pub fn read(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        Self::parse(&raw)
    }

    pub fn base_url(&self) -> String {
        format!("https://127.0.0.1:{}", self.port)
    }

    pub fn is_alive(&self) -> bool {
        crate::platform::process::is_alive(self.pid)
    }
}

pub fn league_lockfile() -> Option<PathBuf> {
    crate::paths::league_dir().map(|d| d.join("lockfile"))
}

pub fn riot_lockfile() -> Option<PathBuf> {
    crate::paths::riot_lockfile()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_league_lockfile() {
        let l = Lockfile::parse("LeagueClient:12345:50289:abcdefghijklmnopqrstuv:https").unwrap();
        assert_eq!(l.pid, 12345);
        assert_eq!(l.port, 50289);
        assert_eq!(l.protocol, "https");
    }

    #[test]
    fn rejects_extra_fields() {
        assert!(Lockfile::parse("LeagueClient:1:2:p:https:extra").is_err());
    }

    #[test]
    fn rejects_wrong_process() {
        assert!(Lockfile::parse("Other:1:2:p:https").is_err());
    }

    #[test]
    fn rejects_zero_port() {
        assert!(Lockfile::parse("LeagueClient:1:0:p:https").is_err());
    }
}
