use std::path::Path;

use crate::error::Result;

/// Restringe o arquivo ao usuário atual. No Windows usa ACL; em outros alvos é no-op.
#[cfg(windows)]
pub fn restrict_file(path: &Path) -> Result<()> {
    crate::platform::windows_acl::restrict_file(path)
}

#[cfg(not(windows))]
pub fn restrict_file(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(windows)]
pub mod dpapi;
#[cfg(windows)]
pub mod process;
#[cfg(windows)]
pub mod remember;
#[cfg(windows)]
pub mod windows_acl;
