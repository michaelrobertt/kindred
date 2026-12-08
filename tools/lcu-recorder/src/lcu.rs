//! Conexão com a LCU local: lockfile, REST e WebSocket (WAMP 1.0).
//!
//! Só aceita destinos de loopback. O certificado da LCU é autoassinado
//! pela Riot; como o app principal, aceitamos o certificado, mas apenas
//! para 127.0.0.1/localhost, então não há tráfego de rede para interceptar.

use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Connector, WebSocket};
use url::Url;

pub struct Target {
    /// `https://127.0.0.1:<porta>` (ou `http://` nos testes).
    pub base: Url,
    password: String,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("base", &self.base.as_str())
            .field("password", &"<redacted>")
            .finish()
    }
}

impl Target {
    pub fn new(base: &str, password: &str) -> Result<Self> {
        let base = Url::parse(base).context("URL base inválida")?;
        match base.host_str() {
            Some("127.0.0.1") | Some("localhost") | Some("[::1]") => {}
            other => bail!("recusado: destino {other:?} não é loopback"),
        }
        if !matches!(base.scheme(), "https" | "http") {
            bail!("esquema não suportado: {}", base.scheme());
        }
        Ok(Self {
            base,
            password: password.to_owned(),
        })
    }

    pub fn from_lockfile(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("não consegui ler {}", path.display()))?;
        let (port, password) = parse_lockfile(&raw)?;
        Self::new(&format!("https://127.0.0.1:{port}"), &password)
    }

    pub fn auth_header(&self) -> String {
        format!("Basic {}", B64.encode(format!("riot:{}", self.password)))
    }

    pub fn http(&self) -> Result<reqwest::blocking::Client> {
        reqwest::blocking::Client::builder()
            .danger_accept_invalid_certs(true)
            .no_proxy()
            .timeout(Duration::from_secs(15))
            .build()
            .context("cliente HTTP")
    }

    pub fn get(
        &self,
        http: &reqwest::blocking::Client,
        path: &str,
    ) -> Result<(u16, Option<serde_json::Value>)> {
        let url = self.base.join(path).context("caminho inválido")?;
        let response = http
            .get(url)
            .header("Authorization", self.auth_header())
            .header("Accept", "application/json")
            .send()
            .with_context(|| format!("GET {path}"))?;
        let status = response.status().as_u16();
        let bytes = response.bytes().context("corpo da resposta")?;
        let value = if bytes.is_empty() {
            None
        } else {
            serde_json::from_slice(&bytes).ok()
        };
        Ok((status, value))
    }

    /// Abre o WebSocket. `subprotocol` pede `wamp` no handshake; algumas
    /// builds aceitam sem ele, então é opcional e o handshake é registrado.
    pub fn websocket(&self, subprotocol: bool) -> Result<(Socket, Option<String>)> {
        let ws_scheme = if self.base.scheme() == "https" {
            "wss"
        } else {
            "ws"
        };
        let host = self.base.host_str().unwrap_or("127.0.0.1");
        let port = self
            .base
            .port_or_known_default()
            .ok_or_else(|| anyhow!("porta ausente"))?;
        let url = format!("{ws_scheme}://{host}:{port}/");
        let mut request = url.as_str().into_client_request()?;
        request.headers_mut().insert(
            "Authorization",
            HeaderValue::from_str(&self.auth_header()).context("header")?,
        );
        if subprotocol {
            request
                .headers_mut()
                .insert("Sec-WebSocket-Protocol", HeaderValue::from_static("wamp"));
        }
        let stream = TcpStream::connect((host, port)).context("conexão TCP com a LCU")?;
        stream.set_nodelay(true).ok();
        let connector = native_tls::TlsConnector::builder()
            .danger_accept_invalid_certs(true)
            .danger_accept_invalid_hostnames(true)
            .build()
            .context("TLS")?;
        let (socket, response) = tungstenite::client_tls_with_config(
            request,
            stream,
            None,
            Some(Connector::NativeTls(connector)),
        )
        .map_err(|e| anyhow!("handshake do WebSocket falhou: {e}"))?;
        let protocol = response
            .headers()
            .get("Sec-WebSocket-Protocol")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        set_read_timeout(&socket, Duration::from_millis(500));
        Ok((socket, protocol))
    }
}

pub type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn set_read_timeout(socket: &Socket, timeout: Duration) {
    match socket.get_ref() {
        MaybeTlsStream::Plain(s) => {
            s.set_read_timeout(Some(timeout)).ok();
        }
        MaybeTlsStream::NativeTls(s) => {
            s.get_ref().set_read_timeout(Some(timeout)).ok();
        }
        _ => {}
    }
}

/// `LeagueClient:<pid>:<porta>:<senha>:https`
pub fn parse_lockfile(raw: &str) -> Result<(u16, String)> {
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() != 5 {
        bail!("lockfile com formato inesperado ({} campos)", parts.len());
    }
    if parts[0] != "LeagueClient" {
        bail!("lockfile não é do LeagueClient (é {:?})", parts[0]);
    }
    let port: u16 = parts[2].parse().context("porta do lockfile")?;
    if port == 0 || parts[3].is_empty() || parts[4] != "https" {
        bail!("lockfile inválido");
    }
    Ok((port, parts[3].to_owned()))
}

pub fn find_lockfile(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p.to_path_buf());
    }
    if let Some(dir) = std::env::var_os("KINDRED_LEAGUE_DIR") {
        let p = PathBuf::from(dir).join("lockfile");
        if p.exists() {
            return Some(p);
        }
    }
    [
        r"C:\Riot Games\League of Legends\lockfile",
        r"C:\Program Files\Riot Games\League of Legends\lockfile",
        r"D:\Riot Games\League of Legends\lockfile",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_loopback() {
        assert!(Target::new("https://example.com:1234", "x").is_err());
        assert!(Target::new("https://10.0.0.2:1234", "x").is_err());
        assert!(Target::new("https://127.0.0.1:1234", "x").is_ok());
    }

    #[test]
    fn parses_lockfile() {
        let (port, pw) = parse_lockfile("LeagueClient:1:50289:abc:https\n").unwrap();
        assert_eq!(port, 50289);
        assert_eq!(pw, "abc");
        assert!(parse_lockfile("Riot Client:1:2:p:https").is_err());
    }

    #[test]
    fn debug_hides_password() {
        let t = Target::new("https://127.0.0.1:1", "supersecret").unwrap();
        assert!(!format!("{t:?}").contains("supersecret"));
    }
}
