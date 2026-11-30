use std::time::Duration;

use crate::error::{Error, Result};

use super::{Field, LoginOptions, LoginReport, TypingMethod};

pub trait LoginSurface {
    fn focus_window(&self) -> Result<()>;
    fn dismiss_modal(&self) -> Result<bool>;
    fn has_login_fields(&self) -> Result<bool>;
    fn focus(&self, field: Field) -> Result<()>;
    fn focused(&self, field: Field) -> Result<bool>;
    fn type_text(&self, field: Field, text: &str, method: TypingMethod) -> Result<()>;
    fn username_value(&self) -> Result<String>;
    fn password_len(&self) -> Result<usize>;
    fn submit(&self) -> Result<()>;
    fn authenticated(&self, timeout: Duration) -> Result<bool>;
    fn aborted(&self) -> bool;
}

fn password_len_matches(expected: &str, actual: usize) -> bool {
    actual == expected.chars().count() || actual == expected.encode_utf16().count()
}

fn type_verified(
    surface: &dyn LoginSurface,
    field: Field,
    text: &str,
    allow_clipboard: bool,
) -> Result<()> {
    let mut methods = vec![TypingMethod::Unicode, TypingMethod::Scancode];
    if allow_clipboard {
        methods.push(TypingMethod::Clipboard);
    }
    for method in methods {
        if surface.aborted() {
            return Err(Error::Cancelled);
        }
        surface.focus(field)?;
        if !surface.focused(field)? {
            return Err(Error::Automation("campo de login não recebeu foco"));
        }
        surface.type_text(field, text, method)?;
        let ok = match field {
            Field::Username => surface.username_value()? == text,
            Field::Password => password_len_matches(text, surface.password_len()?),
        };
        if ok {
            return Ok(());
        }
    }
    Err(Error::Automation(
        "não foi possível confirmar o conteúdo digitado no campo",
    ))
}

pub fn perform(
    surface: &dyn LoginSurface,
    email: &str,
    password: &str,
    options: &LoginOptions,
) -> Result<LoginReport> {
    if surface.aborted() {
        return Err(Error::Cancelled);
    }
    surface.focus_window()?;
    surface.dismiss_modal()?;
    if !surface.has_login_fields()? {
        if surface.authenticated(Duration::from_secs(1))? {
            return Ok(LoginReport::ui("sessão já autenticada"));
        }
        return Err(Error::Automation(
            "formulário de login do Riot Client não encontrado",
        ));
    }
    surface.focus(Field::Username)?;
    if !surface.focused(Field::Username)? {
        return Err(Error::Automation("campo de usuário não recebeu foco"));
    }
    if options.dry_run {
        return Ok(LoginReport::dry_run());
    }
    type_verified(
        surface,
        Field::Username,
        email,
        options.allow_clipboard_fallback,
    )?;
    type_verified(
        surface,
        Field::Password,
        password,
        options.allow_clipboard_fallback,
    )?;
    if surface.aborted() {
        return Err(Error::Cancelled);
    }
    surface.submit()?;
    if surface.authenticated(Duration::from_secs(20))? {
        return Ok(LoginReport::ui("login confirmado pelo Riot Client"));
    }
    if surface.aborted() {
        return Err(Error::Cancelled);
    }
    Err(Error::Automation(
        "login não confirmado; verifique credenciais/captcha/2FA",
    ))
}
