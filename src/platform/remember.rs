use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::model::SecretString;
use crate::paths;
use crate::platform::dpapi;
use crate::vault::storage::write_atomic;

const VERSION: u8 = 1;

pub fn save(password: &str) -> Result<()> {
    let path = paths::remember_path()?;
    save_to(&path, password)
}

pub fn save_to(path: &Path, password: &str) -> Result<()> {
    let blob = dpapi::protect(password.as_bytes())?;
    let mut bytes = Vec::with_capacity(blob.len() + 1);
    bytes.push(VERSION);
    bytes.extend_from_slice(&blob);
    write_atomic(path, &bytes)?;
    crate::platform::restrict_file(path)?;
    Ok(())
}

pub fn load() -> Result<Option<SecretString>> {
    let path = paths::remember_path()?;
    load_from(&path)
}

pub fn load_from(path: &Path) -> Result<Option<SecretString>> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    if bytes.first() != Some(&VERSION) {
        return Err(Error::Invalid("formato de remember desconhecido"));
    }
    let plain = Zeroizing::new(dpapi::unprotect(&bytes[1..])?);
    let text =
        std::str::from_utf8(&plain).map_err(|_| Error::Invalid("remember não contém UTF-8"))?;
    Ok(Some(SecretString::new(text.to_owned())))
}

pub fn clear() -> Result<()> {
    let path = paths::remember_path()?;
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub fn exists() -> bool {
    paths::remember_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn path() -> Result<PathBuf> {
    paths::remember_path()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("remember.bin");
        save_to(&p, "senha mestra de teste").unwrap();
        let got = load_from(&p).unwrap().unwrap();
        assert_eq!(got.expose(), "senha mestra de teste");
    }

    #[test]
    fn missing_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_from(&dir.path().join("nope.bin")).unwrap().is_none());
    }
}
