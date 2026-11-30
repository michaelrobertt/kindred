use std::io::Read;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{HeaderValue, AUTHORIZATION};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::lcu::lockfile::Lockfile;

// O catálogo local de desafios passa de 4 MB; 12 MB cobre esse payload
// sem aceitar respostas ilimitadas.
const MAX_BODY: u64 = 12 * 1024 * 1024;

pub struct LcuClient {
    base: String,
    password: String,
    http: Client,
}

impl Clone for LcuClient {
    fn clone(&self) -> Self {
        Self {
            base: self.base.clone(),
            password: self.password.clone(),
            http: self.http.clone(),
        }
    }
}

impl LcuClient {
    pub fn new(lock: &Lockfile) -> Result<Self> {
        Self::with_base(lock.base_url(), lock.password.expose())
    }

    #[cfg(test)]
    pub(crate) fn for_test(base: &str, password: &str) -> Result<Self> {
        Self::with_base(base.to_owned(), password)
    }

    fn with_base(base: String, password: &str) -> Result<Self> {
        let http = Client::builder()
            .danger_accept_invalid_certs(true)
            .no_proxy()
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| Error::LcuHttp(e.to_string()))?;
        Ok(Self {
            base,
            password: password.to_owned(),
            http,
        })
    }

    fn auth_value(&self) -> Result<HeaderValue> {
        let raw = Zeroizing::new(format!("riot:{}", self.password));
        let encoded = B64.encode(raw.as_bytes());
        let value = HeaderValue::from_str(&format!("Basic {encoded}"))
            .map_err(|_| Error::Lcu("header de autenticação inválido"))?;
        Ok(value)
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.get_with_timeout(path, Duration::from_secs(8))
    }

    /// Leitura com prazo explícito. O dashboard usa prazos curtos para não
    /// transformar um endpoint lento da LCU em tela "desconectada".
    pub fn get_with_timeout<T: DeserializeOwned>(
        &self,
        path: &str,
        timeout: Duration,
    ) -> Result<T> {
        let response = self
            .request(Method::GET, path)
            .timeout(timeout)
            .send()
            .map_err(map_reqwest)?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::LcuHttp(format!("{path}: HTTP {status}")));
        }
        let body = read_limited(response)?;
        serde_json::from_slice(&body).map_err(|_| Error::Lcu("JSON inválido da LCU"))
    }

    pub fn get_bytes(&self, path: &str) -> Result<Vec<u8>> {
        let response = self
            .request(Method::GET, path)
            .send()
            .map_err(|e| Error::LcuHttp(e.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::LcuHttp(format!("{path}: HTTP {status}")));
        }
        read_limited(response)
    }

    pub fn get_optional<T: DeserializeOwned>(&self, path: &str) -> Result<Option<T>> {
        self.get_optional_with_timeout(path, Duration::from_secs(8))
    }

    pub fn get_optional_with_timeout<T: DeserializeOwned>(
        &self,
        path: &str,
        timeout: Duration,
    ) -> Result<Option<T>> {
        let response = self
            .request(Method::GET, path)
            .timeout(timeout)
            .send()
            .map_err(map_reqwest)?;
        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(Error::LcuHttp(format!("{path}: HTTP {status}")));
        }
        let body = read_limited(response)?;
        serde_json::from_slice(&body)
            .map(Some)
            .map_err(|_| Error::Lcu("JSON inválido da LCU"))
    }

    pub fn request_value(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(StatusCode, Option<Value>)> {
        let mut request = self.request(method, path);
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().map_err(map_reqwest)?;
        let status = response.status();
        let bytes = read_limited(response)?;
        let value = if bytes.is_empty() {
            None
        } else {
            serde_json::from_slice(&bytes).ok()
        };
        Ok((status, value))
    }

    pub fn delete_status(&self, path: &str) -> Result<StatusCode> {
        let response = self
            .request(Method::DELETE, path)
            .send()
            .map_err(map_reqwest)?;
        Ok(response.status())
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = format!("{}{}", self.base, path);
        let auth = self.auth_value();
        let mut builder = self.http.request(method, url);
        if let Ok(auth) = auth {
            builder = builder.header(AUTHORIZATION, auth);
        }
        builder
    }

    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            // Any HTTP response means the local API is listening. A 404 is
            // still a live LCU: `/riotclient/region-locale` is not exposed by
            // every League build, so requiring 2xx produced false "closed".
            if self
                .request(Method::GET, "/riotclient/region-locale")
                .send()
                .is_ok()
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        false
    }
}

fn map_reqwest(error: reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::LcuTimeout
    } else {
        Error::LcuHttp(error.to_string())
    }
}

fn read_limited(response: reqwest::blocking::Response) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    response
        .take(MAX_BODY)
        .read_to_end(&mut body)
        .map_err(|e| Error::LcuHttp(e.to_string()))?;
    Ok(body)
}

impl Drop for LcuClient {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.password.zeroize();
    }
}
