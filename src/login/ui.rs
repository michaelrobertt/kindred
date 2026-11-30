use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use uiautomation::controls::ControlType;
use uiautomation::patterns::{UIInvokePattern, UIValuePattern};
use uiautomation::{UIAutomation, UIElement};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

use crate::error::{Error, Result};
use crate::lcu::{detect_riot, rso};

use super::flow::LoginSurface;
use super::input;
use super::{Field, TypingMethod};

fn automation_error(context: &'static str, error: impl std::fmt::Display) -> Error {
    let _ = error;
    Error::Automation(context)
}

fn validate_process(pid: u32) -> Result<()> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .map_err(|_| Error::Automation("não foi possível inspecionar o processo do Riot Client"))?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    };
    let _ = unsafe { CloseHandle(handle) };
    result
        .map_err(|_| Error::Automation("não foi possível validar o executável do Riot Client"))?;
    let path = String::from_utf16_lossy(&buffer[..len as usize]).to_ascii_lowercase();
    if !path.ends_with("\\riot client.exe") && !path.ends_with("\\riotclientservices.exe") {
        return Err(Error::Automation("a janela não pertence ao Riot Client"));
    }
    Ok(())
}

pub struct UiSurface {
    automation: UIAutomation,
    root: UIElement,
    hwnd: HWND,
    panic: Arc<AtomicBool>,
}

impl UiSurface {
    pub fn discover(panic: Arc<AtomicBool>) -> Result<Self> {
        let automation =
            UIAutomation::new().map_err(|e| automation_error("UI Automation indisponível", e))?;
        let matcher = automation
            .create_matcher()
            .classname("Chrome_WidgetWin_1")
            .control_type(ControlType::Window)
            .filter_fn(Box::new(|element: &UIElement| {
                Ok(element.get_name().unwrap_or_default() == "Riot Client")
            }))
            .timeout(2000);
        let root = matcher
            .find_first()
            .map_err(|_| Error::Automation("janela do Riot Client não encontrada"))?;
        let pid = root
            .get_process_id()
            .map_err(|_| Error::Automation("PID da janela indisponível"))?;
        validate_process(pid)?;
        let hwnd: HWND = root
            .get_native_window_handle()
            .map_err(|_| Error::Automation("handle da janela indisponível"))?
            .into();
        if hwnd.is_invalid() {
            return Err(Error::Automation("janela do Riot Client inválida"));
        }
        Ok(Self {
            automation,
            root,
            hwnd,
            panic,
        })
    }

    fn fields(&self) -> Result<(UIElement, UIElement)> {
        let edits = self
            .automation
            .create_matcher()
            .from_ref(&self.root)
            .control_type(ControlType::Edit)
            .timeout(700)
            .find_all()
            .map_err(|_| Error::Automation("campos de login não encontrados"))?;
        let mut username = None;
        let mut password = None;
        for edit in edits {
            let is_password = edit.is_password().unwrap_or(false);
            if is_password {
                password = Some(edit);
                continue;
            }
            let name = edit.get_name().unwrap_or_default().to_ascii_lowercase();
            if username.is_none()
                && (name.contains("user")
                    || name.contains("email")
                    || name.contains("usuário")
                    || name.contains("usuario"))
            {
                username = Some(edit);
            }
        }
        if username.is_none() {
            let retry = self
                .automation
                .create_matcher()
                .from_ref(&self.root)
                .control_type(ControlType::Edit)
                .timeout(300)
                .find_all()
                .map_err(|_| Error::Automation("campo de usuário não encontrado"))?;
            username = retry
                .into_iter()
                .find(|e| !e.is_password().unwrap_or(false));
        }
        match (username, password) {
            (Some(username), Some(password)) => Ok((username, password)),
            _ => Err(Error::Automation("formulário de login incompleto")),
        }
    }

    fn element(&self, field: Field) -> Result<UIElement> {
        let (username, password) = self.fields()?;
        Ok(match field {
            Field::Username => username,
            Field::Password => password,
        })
    }

    fn submit_button(&self) -> Result<UIElement> {
        let (username, _) = self.fields()?;
        let username_top = username
            .get_bounding_rectangle()
            .map(|r| r.get_top())
            .unwrap_or(0);
        let buttons = self
            .automation
            .create_matcher()
            .from_ref(&self.root)
            .control_type(ControlType::Button)
            .timeout(700)
            .find_all()
            .map_err(|_| Error::Automation("botão de login não encontrado"))?;
        let mut candidates: Vec<(i32, UIElement)> = buttons
            .into_iter()
            .filter_map(|button| {
                let class = button.get_classname().unwrap_or_default();
                if !class.contains("icon-button") || !class.contains("disable-shadow") {
                    return None;
                }
                if !button.is_enabled().unwrap_or(false) || button.is_offscreen().unwrap_or(true) {
                    return None;
                }
                let rect = button.get_bounding_rectangle().ok()?;
                if rect.get_width() < 40 || rect.get_height() < 40 || rect.get_top() <= username_top
                {
                    return None;
                }
                Some((rect.get_top(), button))
            })
            .collect();
        candidates.sort_by_key(|(top, _)| *top);
        candidates
            .pop()
            .map(|(_, button)| button)
            .ok_or(Error::Automation("botão de login visível não encontrado"))
    }

    fn click_element(&self, element: &UIElement) -> Result<()> {
        let rect = element
            .get_bounding_rectangle()
            .map_err(|_| Error::Automation("posição do controle indisponível"))?;
        input::click_at(
            rect.get_left() + rect.get_width() / 2,
            rect.get_top() + rect.get_height() / 2,
        )
    }

    fn modal_present(&self) -> Result<bool> {
        let texts = self
            .automation
            .create_matcher()
            .from_ref(&self.root)
            .control_type(ControlType::Text)
            .timeout(250)
            .find_all();
        let Ok(texts) = texts else {
            return Ok(false);
        };
        Ok(texts.iter().any(|text| {
            let name = text.get_name().unwrap_or_default().to_ascii_lowercase();
            name.contains("still there") || name.contains("ainda") || name.contains("inactive")
        }))
    }
}

impl LoginSurface for UiSurface {
    fn focus_window(&self) -> Result<()> {
        if !unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            return Err(Error::Automation("janela do Riot Client foi fechada"));
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
        sleep(Duration::from_millis(120));
        if unsafe { GetForegroundWindow() } != self.hwnd {
            return Err(Error::Automation(
                "não foi possível colocar o Riot Client em primeiro plano",
            ));
        }
        Ok(())
    }

    fn dismiss_modal(&self) -> Result<bool> {
        if !self.modal_present()? {
            return Ok(false);
        }
        let buttons = self
            .automation
            .create_matcher()
            .from_ref(&self.root)
            .control_type(ControlType::Button)
            .timeout(400)
            .find_all()
            .map_err(|_| Error::Automation("modal sem botão de confirmação"))?;
        let confirm = buttons.into_iter().find(|button| {
            let name = button.get_name().unwrap_or_default().to_ascii_lowercase();
            matches!(
                name.as_str(),
                "yes" | "sim" | "continue" | "continuar" | "ok"
            )
        });
        if let Some(button) = confirm {
            if let Ok(pattern) = button.get_pattern::<UIInvokePattern>() {
                let _ = pattern.invoke();
            } else {
                let _ = self.click_element(&button);
            }
            sleep(Duration::from_millis(400));
            if self.modal_present()? {
                return Err(Error::Automation(
                    "não foi possível dispensar o modal do Riot Client",
                ));
            }
            return Ok(true);
        }
        Err(Error::Automation(
            "modal do Riot Client exige intervenção manual",
        ))
    }

    fn has_login_fields(&self) -> Result<bool> {
        Ok(self.fields().is_ok())
    }

    fn focus(&self, field: Field) -> Result<()> {
        let element = self.element(field)?;
        element
            .set_focus()
            .map_err(|e| automation_error("não foi possível focar o campo", e))?;
        sleep(Duration::from_millis(60));
        Ok(())
    }

    fn focused(&self, field: Field) -> Result<bool> {
        Ok(self.element(field)?.has_keyboard_focus().unwrap_or(false))
    }

    fn type_text(&self, field: Field, text: &str, method: TypingMethod) -> Result<()> {
        self.focus(field)?;
        input::clear_field()?;
        match method {
            TypingMethod::Unicode => input::send_text_unicode(text),
            TypingMethod::Scancode => input::send_text_scancode(text),
            TypingMethod::Clipboard => {
                let mut clipboard = arboard::Clipboard::new()
                    .map_err(|_| Error::Automation("clipboard indisponível"))?;
                clipboard
                    .set_text(text.to_owned())
                    .map_err(|_| Error::Automation("não foi possível copiar para o clipboard"))?;
                let pasted = input::paste();
                sleep(Duration::from_millis(180));
                let _ = clipboard.clear();
                pasted
            }
        }
    }

    fn username_value(&self) -> Result<String> {
        self.element(Field::Username)?
            .get_pattern::<UIValuePattern>()
            .map_err(|_| Error::Automation("valor do usuário indisponível"))?
            .get_value()
            .map_err(|_| Error::Automation("valor do usuário indisponível"))
    }

    fn password_len(&self) -> Result<usize> {
        Ok(self
            .element(Field::Password)?
            .get_pattern::<UIValuePattern>()
            .map_err(|_| Error::Automation("valor da senha indisponível"))?
            .get_value()
            .map_err(|_| Error::Automation("valor da senha indisponível"))?
            .chars()
            .count())
    }

    fn submit(&self) -> Result<()> {
        let button = self.submit_button()?;
        if let Ok(pattern) = button.get_pattern::<UIInvokePattern>() {
            if pattern.invoke().is_ok() {
                return Ok(());
            }
        }
        self.click_element(&button)
    }

    fn authenticated(&self, timeout: Duration) -> Result<bool> {
        let deadline = Instant::now() + timeout;
        let mut missing_fields_since = None;
        loop {
            if self.aborted() {
                return Err(Error::Cancelled);
            }
            if let Ok((_, client)) = detect_riot(Duration::from_secs(1)) {
                if let Ok(session) = rso::session(&client) {
                    if session.authenticated() {
                        return Ok(true);
                    }
                }
            }
            if !self.has_login_fields()? {
                let since = *missing_fields_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(2) {
                    return Ok(true);
                }
            } else {
                missing_fields_since = None;
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            sleep(Duration::from_millis(350));
        }
    }

    fn aborted(&self) -> bool {
        self.panic.load(Ordering::SeqCst)
    }
}
