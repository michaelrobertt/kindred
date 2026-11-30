use std::mem::size_of;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, MapVirtualKeyW, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VIRTUAL_KEY, VK_A, VK_BACK, VK_CONTROL, VK_RETURN,
    VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

use crate::error::{Error, Result};

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(Error::Automation("SendInput não entregou todas as teclas"));
    }
    Ok(())
}

fn tap(vk: VIRTUAL_KEY, scan: u16) -> Result<()> {
    send(&[
        key(vk, scan, KEYBD_EVENT_FLAGS(0)),
        key(vk, scan, KEYEVENTF_KEYUP),
    ])
}

pub fn press_enter() -> Result<()> {
    tap(VK_RETURN, 0)
}

pub fn press_backspace() -> Result<()> {
    tap(VK_BACK, 0)
}

pub fn select_all() -> Result<()> {
    send(&[
        key(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_A, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_A, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ])
}

pub fn paste() -> Result<()> {
    send(&[
        key(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, 0, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ])
}

pub fn clear_field() -> Result<()> {
    select_all()?;
    press_backspace()
}

pub fn send_text_unicode(text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().collect();
    for chunk in units.chunks(64) {
        let mut inputs = Vec::with_capacity(chunk.len() * 2);
        for unit in chunk {
            inputs.push(key(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE));
            inputs.push(key(
                VIRTUAL_KEY(0),
                *unit,
                KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            ));
        }
        send(&inputs)?;
        sleep(Duration::from_millis(2));
    }
    Ok(())
}

/// Digitação por scancode; apenas ASCII imprimível e layout compatível.
pub fn send_text_scancode(text: &str) -> Result<()> {
    for ch in text.chars() {
        if !ch.is_ascii() || ch.is_ascii_control() {
            return Err(Error::Automation(
                "texto não representável por scancode ASCII",
            ));
        }
        let mapped = unsafe { VkKeyScanW(ch as u16) };
        if mapped == -1 {
            return Err(Error::Automation("tecla sem scancode neste layout"));
        }
        let vk = VIRTUAL_KEY((mapped as u16) & 0x00ff);
        let shift = ((mapped as u16) >> 8) & 0x01 != 0;
        let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
        if scan == 0 {
            return Err(Error::Automation("scancode não resolvido"));
        }
        if shift {
            send(&[key(VK_SHIFT, 0, KEYBD_EVENT_FLAGS(0))])?;
        }
        send(&[
            key(vk, scan, KEYEVENTF_SCANCODE),
            key(vk, scan, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP),
        ])?;
        if shift {
            send(&[key(VK_SHIFT, 0, KEYEVENTF_KEYUP)])?;
        }
        sleep(Duration::from_millis(3));
    }
    Ok(())
}

pub fn click_at(x: i32, y: i32) -> Result<()> {
    let mut old = POINT::default();
    let saved = unsafe { GetCursorPos(&mut old) }.is_ok();
    unsafe {
        SetCursorPos(x, y).map_err(|e| {
            Error::AutomationDetail(format!("não foi possível posicionar o cursor: {e}"))
        })?;
    }
    sleep(Duration::from_millis(30));
    unsafe {
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        sleep(Duration::from_millis(20));
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    if saved {
        sleep(Duration::from_millis(20));
        let _ = unsafe { SetCursorPos(old.x, old.y) };
    }
    Ok(())
}

pub fn foreground_window() -> isize {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow().0 as isize }
}
