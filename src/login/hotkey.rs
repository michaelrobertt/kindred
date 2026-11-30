use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_Q,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

use crate::error::{Error, Result};

pub const HOTKEY_LABEL: &str = "Ctrl+Alt+Shift+Q";

/// Registered for the process lifetime; the OS releases it on exit.
pub fn start() -> Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let (tx, rx) = mpsc::channel();
    let id = 0x5256;
    thread::Builder::new()
        .name("riftvault-panic-hotkey".to_owned())
        .spawn(move || {
            let registered = unsafe {
                RegisterHotKey(
                    None,
                    id,
                    MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                    VK_Q.0 as u32,
                )
            };
            if registered.is_err() {
                let _ = tx.send(false);
                return;
            }
            let _ = tx.send(true);
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == id {
                    flag.store(true, Ordering::SeqCst);
                    break;
                }
            }
        })
        .map_err(Error::Io)?;
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => Ok(stop),
        Ok(false) => Err(Error::Automation(
            "atalho de pânico indisponível (já em uso)",
        )),
        Err(_) => Err(Error::Automation("atalho de pânico não respondeu")),
    }
}
