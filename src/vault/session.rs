use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::model::{Account, VaultPayload};
use crate::vault::storage::{UnlockedVault, Vault};

pub struct VaultSession {
    path: PathBuf,
    unlocked: Option<UnlockedVault>,
    last_activity: Instant,
    timeout: Duration,
}

impl VaultSession {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            unlocked: None,
            last_activity: Instant::now(),
            timeout: Duration::from_secs(10 * 60),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_unlocked(&self) -> bool {
        self.unlocked.is_some()
    }

    pub fn lock(&mut self) {
        self.unlocked = None;
    }

    pub fn touch(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn set_timeout_minutes(&mut self, minutes: u64) {
        self.timeout = Duration::from_secs(minutes.saturating_mul(60).max(60));
    }

    pub fn should_auto_lock(&self) -> bool {
        self.unlocked.is_some() && self.last_activity.elapsed() >= self.timeout
    }

    pub fn create(&mut self, password: &str) -> Result<()> {
        let payload = VaultPayload::empty();
        let unlocked = Vault::create(&self.path, password, payload)?;
        self.timeout = Duration::from_secs(
            unlocked
                .payload()
                .settings
                .auto_lock_minutes
                .saturating_mul(60)
                .max(60),
        );
        self.unlocked = Some(unlocked);
        self.touch();
        Ok(())
    }

    pub fn create_device(&mut self) -> Result<()> {
        let payload = VaultPayload::empty();
        let unlocked = Vault::create_device(&self.path, payload)?;
        self.timeout = Duration::from_secs(
            unlocked
                .payload()
                .settings
                .auto_lock_minutes
                .saturating_mul(60)
                .max(60),
        );
        self.unlocked = Some(unlocked);
        self.touch();
        Ok(())
    }

    pub fn unlock_device(&mut self) -> Result<()> {
        let unlocked = Vault::open_device(&self.path)?;
        self.timeout = Duration::from_secs(
            unlocked
                .payload()
                .settings
                .auto_lock_minutes
                .saturating_mul(60)
                .max(60),
        );
        self.unlocked = Some(unlocked);
        self.touch();
        Ok(())
    }

    pub fn has_master_password(&self) -> Result<bool> {
        self.unlocked
            .as_ref()
            .map(UnlockedVault::has_master_password)
            .ok_or(Error::Invalid("KINDRED bloqueado"))
    }

    pub fn disable_password(&mut self) -> Result<()> {
        let unlocked = self
            .unlocked
            .as_mut()
            .ok_or(Error::Invalid("KINDRED bloqueado"))?;
        unlocked.disable_password()
    }

    pub fn unlock(&mut self, password: &str) -> Result<()> {
        let unlocked = Vault::open(&self.path, password)?;
        self.timeout = Duration::from_secs(
            unlocked
                .payload()
                .settings
                .auto_lock_minutes
                .saturating_mul(60)
                .max(60),
        );
        self.unlocked = Some(unlocked);
        self.touch();
        Ok(())
    }

    pub fn payload(&self) -> Result<&VaultPayload> {
        self.unlocked
            .as_ref()
            .map(UnlockedVault::payload)
            .ok_or(Error::Invalid("KINDRED bloqueado"))
    }

    pub fn accounts(&self) -> Result<&[Account]> {
        Ok(&self.payload()?.accounts)
    }

    pub fn account(&self, id: uuid::Uuid) -> Result<&Account> {
        self.payload()?.find(id).ok_or(Error::AccountNotFound)
    }

    pub fn mutate<R>(&mut self, f: impl FnOnce(&mut VaultPayload) -> R) -> Result<R> {
        let unlocked = self
            .unlocked
            .as_mut()
            .ok_or(Error::Invalid("KINDRED bloqueado"))?;
        let result = f(unlocked.payload_mut());
        Ok(result)
    }

    pub fn save(&mut self) -> Result<()> {
        let unlocked = self
            .unlocked
            .as_mut()
            .ok_or(Error::Invalid("KINDRED bloqueado"))?;
        unlocked.save()?;
        self.touch();
        Ok(())
    }

    pub fn change_password(&mut self, new_password: &str) -> Result<()> {
        let unlocked = self
            .unlocked
            .as_mut()
            .ok_or(Error::Invalid("KINDRED bloqueado"))?;
        unlocked.change_password(new_password)
    }
}
