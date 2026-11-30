use std::thread::sleep;
use std::time::{Duration, Instant};

use reqwest::Method;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::lcu::client::LcuClient;
use crate::model::SecretString;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RsoSession {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub multifactor: Value,
    #[serde(rename = "authenticationType", default)]
    pub authentication_type: Option<String>,
}

impl RsoSession {
    pub fn needs_credentials(&self) -> bool {
        self.kind.eq_ignore_ascii_case("needs_credentials")
    }

    pub fn needs_multifactor(&self) -> bool {
        let method = self
            .multifactor
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("method_not_set");
        method != "method_not_set" || self.kind.to_ascii_lowercase().contains("multi")
    }

    pub fn authenticated(&self) -> bool {
        !self.needs_credentials() && !self.needs_multifactor() && self.error.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginOutcome {
    Authenticated,
    NeedsInteraction(String),
    Failed { status: u16, code: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogoutOutcome {
    pub authorization_revoked: bool,
    pub session_destroyed: bool,
}

pub fn session(client: &LcuClient) -> Result<RsoSession> {
    client.get("/rso-auth/v1/session")
}

pub fn login(
    client: &LcuClient,
    username: &str,
    password: &SecretString,
    platform_id: &str,
) -> Result<LoginOutcome> {
    if username.trim().is_empty() || password.is_empty() || platform_id.trim().is_empty() {
        return Err(Error::Invalid("credenciais ou platformId vazios"));
    }
    let auth_request = json!({
        "clientId": "riot-client",
        "trustLevels": ["always_trusted"]
    });
    let _ = client.request_value(
        Method::POST,
        "/rso-auth/v2/authorizations",
        Some(&auth_request),
    );

    let credentials = json!({
        "username": username,
        "password": password.expose(),
        "platformId": platform_id
    });
    let (status, body) = client.request_value(
        Method::POST,
        "/rso-auth/v1/authorization/gas",
        Some(&credentials),
    )?;
    match status.as_u16() {
        200..=299 => {
            let outcome = wait_for_outcome(client, Duration::from_secs(10))?;
            Ok(outcome.unwrap_or_else(|| LoginOutcome::Failed {
                status: status.as_u16(),
                code: Some("sessao_nao_autenticada".to_owned()),
            }))
        }
        404 | 405 => {
            // Fallback documentado por KBotExt; não é o caminho preferido.
            let credentials_body = json!({
                "username": username,
                "password": password.expose(),
                "persistLogin": false
            });
            let (status, fallback_response) = client.request_value(
                Method::PUT,
                "/rso-auth/v1/session/credentials",
                Some(&credentials_body),
            )?;
            if status.is_success() {
                if let Some(outcome) = wait_for_outcome(client, Duration::from_secs(10))? {
                    return Ok(outcome);
                }
            }
            Ok(LoginOutcome::Failed {
                status: status.as_u16(),
                code: error_code(&fallback_response),
            })
        }
        401 | 403 => Ok(LoginOutcome::NeedsInteraction(
            "captcha, MFA ou credenciais recusadas".to_owned(),
        )),
        429 => Ok(LoginOutcome::Failed {
            status: 429,
            code: Some("rate_limited".to_owned()),
        }),
        _ => Ok(LoginOutcome::Failed {
            status: status.as_u16(),
            code: error_code(&body),
        }),
    }
}

fn wait_for_outcome(client: &LcuClient, timeout: Duration) -> Result<Option<LoginOutcome>> {
    let start = Instant::now();
    loop {
        let state = session(client)?;
        if state.needs_multifactor() {
            return Ok(Some(LoginOutcome::NeedsInteraction(
                "MFA exigido pelo Riot Client".to_owned(),
            )));
        }
        if state.authenticated() {
            return Ok(Some(LoginOutcome::Authenticated));
        }
        if start.elapsed() >= timeout {
            return Ok(None);
        }
        sleep(Duration::from_millis(500));
    }
}

fn error_code(body: &Option<Value>) -> Option<String> {
    let value = body.as_ref()?;
    for key in ["errorCode", "type", "code"] {
        if let Some(code) = value.get(key).and_then(Value::as_str) {
            if !code.is_empty() && code.len() <= 80 {
                return Some(code.to_owned());
            }
        }
    }
    None
}

pub fn logout(client: &LcuClient) -> Result<LogoutOutcome> {
    let auth_status = client.delete_status("/rso-auth/v1/authorization")?;
    let session_status = client.delete_status("/rso-auth/v1/session")?;
    let session_destroyed = session_status.is_success();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let state = session(client)?;
        if state.needs_credentials() {
            return Ok(LogoutOutcome {
                authorization_revoked: auth_status.is_success(),
                session_destroyed,
            });
        }
        if Instant::now() >= deadline {
            return Err(Error::Invalid("logout não confirmado pelo Riot Client"));
        }
        sleep(Duration::from_millis(400));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpmock::prelude::*;

    #[test]
    fn gas_login_authenticates() {
        let server = MockServer::start();
        let auth = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v2/authorizations");
            then.status(200).json_body(json!({"ok": true}));
        });
        let gas = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v1/authorization/gas");
            then.status(200).json_body(json!({"ok": true}));
        });
        let _session = server.mock(|when, then| {
            when.method(GET).path("/rso-auth/v1/session");
            then.status(200).json_body(
                json!({"type":"authorized","error":"","multifactor":{"method":"method_not_set"}}),
            );
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let outcome = login(
            &client,
            "usuario@example.invalid",
            &SecretString::from("segredo-de-teste"),
            "BR1",
        )
        .unwrap();
        assert_eq!(outcome, LoginOutcome::Authenticated);
        auth.assert();
        gas.assert();
    }

    #[test]
    fn fallback_credentials_endpoint_is_used_on_404() {
        let server = MockServer::start();
        let _auth = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v2/authorizations");
            then.status(200).json_body(json!({}));
        });
        let gas = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v1/authorization/gas");
            then.status(404).json_body(json!({"errorCode":"NOT_FOUND"}));
        });
        let fallback = server.mock(|when, then| {
            when.method(PUT).path("/rso-auth/v1/session/credentials");
            then.status(200).json_body(json!({"ok": true}));
        });
        let _session = server.mock(|when, then| {
            when.method(GET).path("/rso-auth/v1/session");
            then.status(200)
                .json_body(json!({"type":"authorized","error":""}));
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let outcome = login(
            &client,
            "usuario@example.invalid",
            &SecretString::from("segredo-de-teste"),
            "BR1",
        )
        .unwrap();
        assert_eq!(outcome, LoginOutcome::Authenticated);
        gas.assert();
        fallback.assert();
    }

    #[test]
    fn mfa_becomes_needs_interaction() {
        let server = MockServer::start();
        let _auth = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v2/authorizations");
            then.status(200).json_body(json!({}));
        });
        let _gas = server.mock(|when, then| {
            when.method(POST).path("/rso-auth/v1/authorization/gas");
            then.status(200).json_body(json!({}));
        });
        let _session = server.mock(|when, then| {
            when.method(GET).path("/rso-auth/v1/session");
            then.status(200)
                .json_body(json!({"type":"multifactor","multifactor":{"method":"email"}}));
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let outcome = login(
            &client,
            "usuario@example.invalid",
            &SecretString::from("segredo-de-teste"),
            "BR1",
        )
        .unwrap();
        assert!(matches!(outcome, LoginOutcome::NeedsInteraction(_)));
    }
}
