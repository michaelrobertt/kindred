use std::ffi::c_void;
use std::ptr;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

use crate::error::{Error, Result};

const ENTROPY: &[u8] = b"riftvault-remember-v1";
const VAULT_KEY_ENTROPY: &[u8] = b"riftvault-device-key-v1";

pub fn protect(plaintext: &[u8]) -> Result<Vec<u8>> {
    protect_with_entropy(plaintext, ENTROPY)
}

pub fn unprotect(ciphertext: &[u8]) -> Result<Vec<u8>> {
    unprotect_with_entropy(ciphertext, ENTROPY)
}

pub fn protect_vault_key(plaintext: &[u8]) -> Result<Vec<u8>> {
    protect_with_entropy(plaintext, VAULT_KEY_ENTROPY)
}

pub fn unprotect_vault_key(ciphertext: &[u8]) -> Result<Vec<u8>> {
    unprotect_with_entropy(ciphertext, VAULT_KEY_ENTROPY)
}

fn protect_with_entropy(plaintext: &[u8], entropy_bytes: &[u8]) -> Result<Vec<u8>> {
    if plaintext.is_empty() {
        return Err(Error::Invalid("segredo vazio"));
    }
    let mut input = plaintext.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut entropy = entropy_bytes.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let status = unsafe {
        CryptProtectData(
            &in_blob,
            PCWSTR(ptr::null()),
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    };
    input.zeroize();
    entropy.zeroize();
    status.map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
    if out.pbData.is_null() {
        return Err(Error::Invalid("DPAPI retornou blob vazio"));
    }
    let result = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast::<c_void>())));
    }
    Ok(result)
}

fn unprotect_with_entropy(ciphertext: &[u8], entropy_bytes: &[u8]) -> Result<Vec<u8>> {
    if ciphertext.is_empty() {
        return Err(Error::Invalid("blob DPAPI vazio"));
    }
    let mut input = ciphertext.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_mut_ptr(),
    };
    let mut entropy = entropy_bytes.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy.len() as u32,
        pbData: entropy.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let status = unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            Some(&entropy_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )
    };
    input.zeroize();
    entropy.zeroize();
    status.map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
    if out.pbData.is_null() {
        return Err(Error::Invalid("DPAPI retornou blob vazio"));
    }
    let result = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast::<c_void>())));
    }
    Ok(result)
}

use zeroize::Zeroize;
