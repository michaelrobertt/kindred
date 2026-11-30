use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, NO_MULTIPLE_TRUSTEE, SET_ACCESS,
    SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_USER, TRUSTEE_W,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION, NO_INHERITANCE,
    PROTECTED_DACL_SECURITY_INFORMATION, PSID, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::error::{Error, Result};

const FILE_ALL_ACCESS: u32 = 0x001F_01FF;

/// Define uma DACL explícita concedendo acesso total apenas ao SID do usuário atual.
/// Remove herança e entradas de outros usuários/grupos. Não altera o proprietário.
pub fn restrict_file(path: &Path) -> Result<()> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;

    let mut needed = 0u32;
    unsafe {
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
    }
    if needed == 0 {
        let _ = unsafe { CloseHandle(token) };
        return Err(Error::Invalid(
            "não foi possível dimensionar o token do usuário",
        ));
    }
    let mut buffer = vec![0u8; needed as usize];
    let info = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            needed,
            &mut needed,
        )
    };
    let _ = unsafe { CloseHandle(token) };
    info.map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
    if buffer.len() < std::mem::size_of::<TOKEN_USER>() {
        return Err(Error::Invalid("token do usuário inválido"));
    }
    let user: &TOKEN_USER = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    if user.User.Sid.0.is_null() {
        return Err(Error::Invalid("SID do usuário ausente"));
    }

    let trustee = TRUSTEE_W {
        pMultipleTrustee: ptr::null_mut(),
        MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
        TrusteeForm: TRUSTEE_IS_SID,
        TrusteeType: TRUSTEE_IS_USER,
        ptstrName: PWSTR(user.User.Sid.0.cast::<u16>()),
    };
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: FILE_ALL_ACCESS,
        grfAccessMode: SET_ACCESS,
        grfInheritance: NO_INHERITANCE,
        Trustee: trustee,
    };
    let mut dacl: *mut ACL = ptr::null_mut();
    let acl_status = unsafe { SetEntriesInAclW(Some(&[entry]), None, &mut dacl) };
    if acl_status != ERROR_SUCCESS || dacl.is_null() {
        return Err(Error::Io(std::io::Error::from_raw_os_error(
            acl_status.0 as i32,
        )));
    }

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let set_status = unsafe {
        SetNamedSecurityInfoW(
            PCWSTR(wide.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(dacl.cast_const()),
            None,
        )
    };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(dacl.cast::<c_void>())));
    }
    if set_status != ERROR_SUCCESS {
        return Err(Error::Io(std::io::Error::from_raw_os_error(
            set_status.0 as i32,
        )));
    }
    Ok(())
}

#[allow(dead_code)]
fn _assert_psid_send(_sid: PSID) {}
