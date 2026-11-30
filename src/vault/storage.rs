use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::model::{VaultPayload, VAULT_FORMAT_VERSION};
use crate::paths::{backup_path, older_backup_path};
use crate::platform::dpapi;
use crate::vault::crypto;
use crate::vault::format::{KdfHeader, KeyWrap, VaultEnvelope, DEVICE_KEY_ALGORITHM};
use crate::vault::VaultKey;

/// Limite defensivo para o envelope. A maior base local real tem alguns KiB;
/// qualquer arquivo muito maior é lixo ou tentativa de exaustão de memória.
pub const MAX_ENVELOPE_BYTES: u64 = 1024 * 1024;

pub struct Vault;

impl Vault {
    pub fn create(path: &Path, password: &str, payload: VaultPayload) -> Result<UnlockedVault> {
        if password.is_empty() {
            return Err(Error::Invalid("a senha mestra não pode ser vazia"));
        }
        if path.exists() {
            return Err(Error::Invalid("os dados locais já existem; use unlock"));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let kdf = KdfHeader::new_default();
        let key = crypto::derive_key(password, &kdf)?;
        let envelope = crypto::seal(&payload, &key, &kdf, Utc::now())?;
        let bytes = serde_json::to_vec_pretty(&envelope)?;
        write_atomic(path, &bytes)?;
        crate::platform::restrict_file(path)?;
        Ok(UnlockedVault {
            path: path.to_path_buf(),
            envelope,
            key,
            payload,
        })
    }

    /// Cria uma base local sem senha mestra: a chave aleatória é selada pelo DPAPI
    /// do usuário Windows atual. O conteúdo continua cifrado em repouso.
    pub fn create_device(path: &Path, payload: VaultPayload) -> Result<UnlockedVault> {
        if path.exists() {
            return Err(Error::Invalid("os dados locais já existem; use unlock"));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let kdf = KdfHeader::new_default();
        let key = VaultKey::random();
        let wrap = wrap_device_key(&key)?;
        let envelope = crypto::seal_with_wrap(&payload, &key, &kdf, Utc::now(), Some(wrap))?;
        let bytes = serde_json::to_vec_pretty(&envelope)?;
        write_atomic(path, &bytes)?;
        crate::platform::restrict_file(path)?;
        Ok(UnlockedVault {
            path: path.to_path_buf(),
            envelope,
            key,
            payload,
        })
    }

    pub fn open_device(path: &Path) -> Result<UnlockedVault> {
        let envelope = read_envelope(path)?;
        let wrap = envelope
            .key_wrap
            .as_ref()
            .ok_or(Error::InvalidVault("o KINDRED exige senha mestra"))?;
        let blob = B64.decode(wrap.blob_b64.as_bytes())?;
        let plain = Zeroizing::new(dpapi::unprotect_vault_key(&blob)?);
        let key = VaultKey::from_bytes(&plain)?;
        let payload = crypto::open_with_key(&envelope, &key)?;
        Ok(UnlockedVault {
            path: path.to_path_buf(),
            envelope,
            key,
            payload,
        })
    }

    pub fn open(path: &Path, password: &str) -> Result<UnlockedVault> {
        let envelope = read_envelope(path)?;
        let key = crypto::derive_key(password, &envelope.kdf)?;
        let payload = crypto::open_with_key(&envelope, &key)?;
        Ok(UnlockedVault {
            path: path.to_path_buf(),
            envelope,
            key,
            payload,
        })
    }

    /// Abre sem saber de antemão se a base local usa senha mestra ou DPAPI.
    /// A senha só é exigida quando o envelope não tem 'key_wrap'.
    pub fn open_auto(path: &Path, password: Option<&str>) -> Result<UnlockedVault> {
        let envelope = read_envelope(path)?;
        if envelope.key_wrap.is_some() {
            Self::open_device(path)
        } else {
            let password = password.ok_or(Error::InvalidVault("o KINDRED exige senha mestra"))?;
            Self::open(path, password)
        }
    }

    /// Caminhos candidatos, do principal para os backups mais antigos.
    pub fn candidates(path: &Path) -> [PathBuf; 4] {
        [
            path.to_path_buf(),
            crate::paths::backup_path(path),
            crate::paths::older_backup_path(path, 1),
            crate::paths::older_backup_path(path, 2),
        ]
    }

    /// Informa se algum envelope legível exige senha. Serve para o CLI não
    /// pedir senha a uma base local de dispositivo (e não travar em stdin).
    pub fn any_requires_password(path: &Path) -> Result<bool> {
        let mut found = false;
        for candidate in Self::candidates(path) {
            if !candidate.exists() {
                continue;
            }
            if let Ok(envelope) = read_envelope(&candidate) {
                found = true;
                if envelope.key_wrap.is_none() {
                    return Ok(true);
                }
            }
        }
        if found {
            Ok(false)
        } else {
            Err(Error::InvalidVault("nenhum envelope válido encontrado"))
        }
    }

    /// Recupera a base local mais nova que ainda abre, restaurando o principal de
    /// forma atômica. Devolve também o caminho de onde o conteúdo veio.
    pub fn recover(path: &Path, password: Option<&str>) -> Result<(UnlockedVault, PathBuf)> {
        let mut last_error = None;
        for candidate in Self::candidates(path) {
            if !candidate.exists() {
                continue;
            }
            match Self::open_auto(&candidate, password) {
                Ok(vault) => {
                    if candidate != path {
                        let bytes = std::fs::read(&candidate)?;
                        write_atomic(path, &bytes)?;
                        crate::platform::restrict_file(path)?;
                        let reopened = Self::open_auto(path, password)?;
                        return Ok((reopened, candidate));
                    }
                    return Ok((vault, candidate));
                }
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or(Error::InvalidVault("nenhum backup válido encontrado")))
    }
}

pub struct UnlockedVault {
    path: PathBuf,
    envelope: VaultEnvelope,
    key: VaultKey,
    payload: VaultPayload,
}

impl UnlockedVault {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn payload(&self) -> &VaultPayload {
        &self.payload
    }

    pub fn payload_mut(&mut self) -> &mut VaultPayload {
        &mut self.payload
    }

    pub fn save(&mut self) -> Result<()> {
        self.payload.updated_at = Utc::now();
        if self.payload.version != VAULT_FORMAT_VERSION {
            return Err(Error::UnsupportedVault(self.payload.version));
        }
        let envelope = crypto::seal_with_wrap(
            &self.payload,
            &self.key,
            &self.envelope.kdf,
            self.envelope.created_at,
            self.envelope.key_wrap.clone(),
        )?;
        let bytes = serde_json::to_vec_pretty(&envelope)?;
        backup_before_save(&self.path)?;
        write_atomic(&self.path, &bytes)?;
        crate::platform::restrict_file(&self.path)?;
        self.envelope = envelope;
        Ok(())
    }

    pub fn change_password(&mut self, new_password: &str) -> Result<()> {
        if new_password.is_empty() {
            return Err(Error::Invalid("a senha mestra não pode ser vazia"));
        }
        let kdf = KdfHeader::new_default();
        let new_key = crypto::derive_key(new_password, &kdf)?;
        let envelope = crypto::seal(&self.payload, &new_key, &kdf, self.envelope.created_at)?;
        let bytes = serde_json::to_vec_pretty(&envelope)?;
        backup_before_save(&self.path)?;
        write_atomic(&self.path, &bytes)?;
        crate::platform::restrict_file(&self.path)?;
        self.envelope = envelope;
        self.key = new_key;
        Ok(())
    }

    pub fn has_master_password(&self) -> bool {
        self.envelope.key_wrap.is_none()
    }

    /// Remove a senha mestra mantendo o conteúdo cifrado por uma chave
    /// aleatória protegida pelo DPAPI do usuário atual.
    pub fn disable_password(&mut self) -> Result<()> {
        let key = VaultKey::random();
        let wrap = wrap_device_key(&key)?;
        let envelope = crypto::seal_with_wrap(
            &self.payload,
            &key,
            &self.envelope.kdf,
            self.envelope.created_at,
            Some(wrap),
        )?;
        let bytes = serde_json::to_vec_pretty(&envelope)?;
        backup_before_save(&self.path)?;
        write_atomic(&self.path, &bytes)?;
        crate::platform::restrict_file(&self.path)?;
        self.envelope = envelope;
        self.key = key;
        Ok(())
    }
}

fn wrap_device_key(key: &VaultKey) -> Result<KeyWrap> {
    let blob = dpapi::protect_vault_key(key.as_bytes())?;
    Ok(KeyWrap {
        algorithm: DEVICE_KEY_ALGORITHM.to_owned(),
        blob_b64: B64.encode(blob),
    })
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or(Error::Invalid("caminho dos dados locais sem pasta pai"))?;
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(Error::Invalid("nome de arquivo inválido"))?;
    let temp = parent.join(format!(".{name}.tmp-{}", Uuid::new_v4()));
    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        crate::platform::restrict_file(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    write_result
}

fn backup_before_save(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let backup = backup_path(path);
    if backup.exists() {
        for i in (1..=2).rev() {
            let from = older_backup_path(path, i);
            let to = older_backup_path(path, i + 1);
            if from.exists() {
                let _ = fs::rename(from, to);
            }
        }
        let _ = fs::rename(&backup, older_backup_path(path, 1));
    }
    fs::copy(path, &backup)?;
    crate::platform::restrict_file(&backup)?;
    let _ = File::open(&backup).and_then(|f| f.sync_all());
    Ok(())
}

pub fn read_envelope(path: &Path) -> Result<VaultEnvelope> {
    let size = fs::metadata(path)?.len();
    if size > MAX_ENVELOPE_BYTES {
        return Err(Error::InvalidVault("envelope maior que o limite"));
    }
    let bytes = fs::read(path)?;
    if bytes.len() as u64 > MAX_ENVELOPE_BYTES {
        return Err(Error::InvalidVault("envelope maior que o limite"));
    }
    let envelope: VaultEnvelope = serde_json::from_slice(&bytes)?;
    envelope.validate()?;
    Ok(envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Account;
    use crate::model::SecretString;
    use base64::Engine;

    fn temp_vault() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        (dir, path)
    }

    #[test]
    fn create_open_roundtrip() {
        let (_dir, path) = temp_vault();
        let payload = VaultPayload::empty();
        let mut v = Vault::create(&path, "senha forte", payload).unwrap();
        v.payload_mut().accounts.push(Account::new(
            "teste@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Teste".to_owned(),
        ));
        v.save().unwrap();
        drop(v);
        let v = Vault::open(&path, "senha forte").unwrap();
        assert_eq!(v.payload().accounts.len(), 1);
        assert_eq!(v.payload().accounts[0].email, "teste@example.invalid");
    }

    #[test]
    fn wrong_password_does_not_open() {
        let (_dir, path) = temp_vault();
        let _v = Vault::create(&path, "senha forte", VaultPayload::empty()).unwrap();
        assert!(matches!(
            Vault::open(&path, "senha errada"),
            Err(Error::Unlock)
        ));
    }

    #[test]
    fn tampering_fails() {
        let (_dir, path) = temp_vault();
        let _v = Vault::create(&path, "senha forte", VaultPayload::empty()).unwrap();
        let mut env = read_envelope(&path).unwrap();
        let mut bytes = base64::engine::general_purpose::STANDARD
            .decode(env.ciphertext_b64.as_bytes())
            .unwrap();
        bytes[0] ^= 0x01;
        env.ciphertext_b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let file = serde_json::to_vec_pretty(&env).unwrap();
        crate::vault::storage::write_atomic(&path, &file).unwrap();
        assert!(matches!(
            Vault::open(&path, "senha forte"),
            Err(Error::Unlock)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn device_vault_roundtrip_and_optional_password() {
        let (_dir, path) = temp_vault();
        let mut v = Vault::create_device(&path, VaultPayload::empty()).unwrap();
        assert!(!v.has_master_password());
        v.payload_mut().accounts.push(Account::new(
            "teste@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Teste".to_owned(),
        ));
        v.save().unwrap();
        drop(v);
        let mut v = Vault::open_device(&path).unwrap();
        assert_eq!(v.payload().accounts.len(), 1);
        assert!(!v.has_master_password());
        v.change_password("senha mestra longa").unwrap();
        assert!(v.has_master_password());
        drop(v);
        assert!(matches!(
            Vault::open_device(&path),
            Err(Error::InvalidVault(_))
        ));
        let mut v = Vault::open(&path, "senha mestra longa").unwrap();
        v.disable_password().unwrap();
        drop(v);
        let v = Vault::open_device(&path).unwrap();
        assert_eq!(v.payload().accounts.len(), 1);
    }

    #[test]
    fn backup_is_created_on_second_save() {
        let (_dir, path) = temp_vault();
        let mut v = Vault::create(&path, "senha forte", VaultPayload::empty()).unwrap();
        v.save().unwrap();
        assert!(backup_path(&path).exists());
    }

    #[test]
    fn open_auto_asks_password_only_when_needed() {
        let (_dir, path) = temp_vault();
        let _v = Vault::create(&path, "senha forte", VaultPayload::empty()).unwrap();
        assert!(Vault::any_requires_password(&path).unwrap());
        assert!(matches!(
            Vault::open_auto(&path, None),
            Err(Error::InvalidVault(_))
        ));
        assert!(Vault::open_auto(&path, Some("senha forte")).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn open_auto_opens_device_vault_without_password() {
        let (_dir, path) = temp_vault();
        let _v = Vault::create_device(&path, VaultPayload::empty()).unwrap();
        assert!(!Vault::any_requires_password(&path).unwrap());
        assert!(Vault::open_auto(&path, None).is_ok());
    }

    #[test]
    fn oversized_envelope_is_rejected_before_parsing() {
        let (_dir, path) = temp_vault();
        std::fs::write(&path, vec![b'{'; (MAX_ENVELOPE_BYTES + 1) as usize]).unwrap();
        assert!(matches!(
            read_envelope(&path),
            Err(Error::InvalidVault("envelope maior que o limite"))
        ));
    }

    #[test]
    fn recover_restores_corrupted_primary_from_backup() {
        let (_dir, path) = temp_vault();
        let mut v = Vault::create(&path, "senha forte", VaultPayload::empty()).unwrap();
        v.payload_mut().accounts.push(Account::new(
            "teste@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Teste".to_owned(),
        ));
        v.save().unwrap();
        // A segunda gravação copia o estado com a conta para o backup.
        v.save().unwrap();
        drop(v);
        std::fs::write(&path, b"{").unwrap();
        let (recovered, source) = Vault::recover(&path, Some("senha forte")).unwrap();
        assert_eq!(source, backup_path(&path));
        assert_eq!(recovered.payload().accounts.len(), 1);
        assert!(Vault::open(&path, "senha forte").is_ok());
    }
}
