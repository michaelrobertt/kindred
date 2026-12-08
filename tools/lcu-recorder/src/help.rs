//! Salva o esquema que a própria LCU declara (`/help?format=Full`).
//!
//! É a fonte mais crua disponível sobre o contrato da API: tipos, campos,
//! funções e nomes de eventos da build instalada. Docs da comunidade são
//! derivadas disso e envelhecem a cada patch.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::lcu::Target;
use crate::redact::Redactor;

const ATTEMPTS: &[&str] = &[
    "/help?format=Full",
    "/help",
    "/swagger/v3/openapi.json",
    "/swagger/v2/swagger.json",
];

pub fn dump(t: &Target, out_dir: &Path) -> Result<PathBuf> {
    let http = t.http()?;
    let build = t
        .get(&http, "/system/v1/builds")
        .ok()
        .and_then(|(_, v)| v)
        .and_then(|v| v.get("version").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned());
    let mut redactor = Redactor::new();
    let mut attempts = Vec::new();
    let mut bodies = serde_json::Map::new();
    for path in ATTEMPTS {
        match t.get(&http, path) {
            Ok((status, body)) => {
                attempts.push(json!({"path": path, "status": status, "json": body.is_some()}));
                if (200..300).contains(&status) {
                    if let Some(body) = body {
                        // Esquema não tem dado de jogador; só os detectores de
                        // padrão rodam, para não apagar nomes de campo como
                        // "accessToken" que são justamente o contrato.
                        bodies.insert((*path).to_owned(), redactor.scrub_patterns(&body));
                    }
                }
            }
            Err(e) => attempts.push(json!({"path": path, "error": format!("{e:#}")})),
        }
    }
    std::fs::create_dir_all(out_dir)?;
    let safe_build: String = build
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let path = out_dir.join(format!("lcu-help-{safe_build}.json"));
    let doc = json!({
        "format": "kindred-lcu-help",
        "format_version": 1,
        "build": build,
        "captured_at": chrono::Utc::now().to_rfc3339(),
        "attempts": attempts,
        "bodies": bodies,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&doc)?)
        .with_context(|| format!("gravar {}", path.display()))?;
    Ok(path)
}
