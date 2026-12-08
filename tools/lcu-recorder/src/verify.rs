//! Portão de vazamento: roda sobre o JSONL pronto, independente do
//! redator. Se o redator tiver um bug, este scan é a segunda opinião.

use std::path::Path;

use anyhow::{Context, Result};
use regex::Regex;
use serde_json::Value;

use crate::redact::{normalize, PSEUDONYM_PREFIX, REDACTED};

#[derive(Debug, Default)]
pub struct Report {
    pub lines: usize,
    pub findings: Vec<String>,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.findings.is_empty()
    }
}

struct Detectors {
    jwt: Regex,
    uuid: Regex,
    blob: Regex,
    jid: Regex,
    basic: Regex,
}

pub fn verify_file(path: &Path, forbid: &[String]) -> Result<Report> {
    let text = std::fs::read_to_string(path).with_context(|| format!("ler {}", path.display()))?;
    Ok(verify_text(&text, forbid))
}

pub fn verify_text(text: &str, forbid: &[String]) -> Report {
    let d = Detectors {
        jwt: Regex::new(r"eyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}").unwrap(),
        uuid: Regex::new(r"(?i)[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
            .unwrap(),
        blob: Regex::new(r"[A-Za-z0-9_+=-]{32,}").unwrap(),
        jid: Regex::new(r"@[A-Za-z0-9.-]*pvp\.net").unwrap(),
        basic: Regex::new(r"(?i)basic [A-Za-z0-9+/=]{8,}").unwrap(),
    };
    let forbid: Vec<String> = forbid
        .iter()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| f.len() >= 3)
        .collect();
    let mut report = Report::default();
    let mut last_seq: Option<u64> = None;
    let mut saw_end = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if line.trim().is_empty() {
            continue;
        }
        report.lines += 1;
        let lower = line.to_lowercase();
        for f in &forbid {
            if lower.contains(f) {
                report
                    .findings
                    .push(format!("linha {n}: contém um termo proibido ({})", mask(f)));
            }
        }
        let value: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => {
                report.findings.push(format!("linha {n}: JSON inválido"));
                continue;
            }
        };
        let kind = value.get("t").and_then(Value::as_str).unwrap_or_default();
        if n == 1 && kind != "meta" {
            report.warnings.push("a primeira linha não é `meta`".into());
        }
        if kind == "end" {
            saw_end = true;
        }
        if let Some(seq) = value.get("seq").and_then(Value::as_u64) {
            if last_seq.is_some_and(|prev| seq != prev + 1) {
                report
                    .warnings
                    .push(format!("linha {n}: seq pulou de {last_seq:?} para {seq}"));
            }
            last_seq = Some(seq);
        }
        // Regras por chave valem para payloads da LCU; os detectores de
        // padrão valem para a linha inteira (contagens do `end` são números
        // sob chaves como "secrets" e não são segredo).
        if let Some(obj) = value.as_object() {
            for (k, v) in obj {
                let ctx = if matches!(k.as_str(), "data" | "frame") {
                    Ctx::Normal
                } else {
                    Ctx::PatternsOnly
                };
                walk(v, &format!("$.{k}"), n, &d, &mut report, ctx);
            }
        }
    }
    if !saw_end {
        report
            .warnings
            .push("sem registro `end`: a captura foi interrompida (Ctrl+C?)".into());
    }
    report
}

#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    PatternsOnly,
    Normal,
    Identity,
    Secret,
}

const SECRET_FRAGMENTS: &[&str] = &[
    "password",
    "passwd",
    "token",
    "secret",
    "jwt",
    "authorization",
    "cookie",
    "signature",
    "ticket",
    "credential",
    "privatekey",
    "entitlement",
    "apikey",
];
const IDENTITY_KEYS: &[&str] = &[
    "puuid",
    "summonerid",
    "accountid",
    "playerid",
    "obfuscatedpuuid",
    "obfuscatedsummonerid",
    "gamename",
    "tagline",
    "summonername",
    "summonerinternalname",
    "internalname",
    "displayname",
    "playeralias",
    "riotid",
    "riotidgamename",
    "riotidtagline",
    "multiuserchatid",
    "chatroomname",
    "conversationid",
    "pid",
    "jid",
];

fn walk(v: &Value, path: &str, line: usize, d: &Detectors, r: &mut Report, ctx: Ctx) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                let norm = normalize(k);
                let next = if ctx != Ctx::Normal {
                    ctx
                } else if SECRET_FRAGMENTS.iter().any(|f| norm.contains(f)) {
                    Ctx::Secret
                } else if IDENTITY_KEYS.contains(&norm.as_str()) {
                    Ctx::Identity
                } else {
                    Ctx::Normal
                };
                walk(child, &format!("{path}.{k}"), line, d, r, next);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                walk(child, &format!("{path}[{i}]"), line, d, r, ctx);
            }
        }
        Value::String(s) => check_string(s, path, line, d, r, ctx),
        Value::Number(_) if ctx == Ctx::Secret => r.findings.push(format!(
            "linha {line}: {path} é segredo e ainda tem valor numérico"
        )),
        _ => {}
    }
}

fn check_string(s: &str, path: &str, line: usize, d: &Detectors, r: &mut Report, ctx: Ctx) {
    let clean = s.is_empty() || s == REDACTED || s.starts_with(PSEUDONYM_PREFIX);
    match ctx {
        Ctx::Secret if !(s.is_empty() || s == REDACTED) => r.findings.push(format!(
            "linha {line}: {path} é segredo e não está redigido ({})",
            mask(s)
        )),
        Ctx::Identity if !clean => r.findings.push(format!(
            "linha {line}: {path} é identidade e não está pseudonimizado ({})",
            mask(s)
        )),
        _ => {}
    }
    for (name, re) in [
        ("JWT", &d.jwt),
        ("UUID", &d.uuid),
        ("JID @pvp.net", &d.jid),
        ("header Basic", &d.basic),
    ] {
        if let Some(m) = re.find(s) {
            r.findings.push(format!(
                "linha {line}: {path} tem {name} ({})",
                mask(m.as_str())
            ));
        }
    }
    for m in d.blob.find_iter(s) {
        if !m.as_str().starts_with(PSEUDONYM_PREFIX) {
            r.findings.push(format!(
                "linha {line}: {path} tem blob longo ({})",
                mask(m.as_str())
            ));
        }
    }
}

/// Nunca imprime o valor inteiro: 3 primeiros caracteres + tamanho.
fn mask(s: &str) -> String {
    let head: String = s.chars().take(3).collect();
    format!("{head}… {} chars", s.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::Redactor;
    use serde_json::json;

    #[test]
    fn flags_raw_values_and_forbidden_terms() {
        let text = [
            json!({"t":"meta","seq":0,"ms":0}).to_string(),
            json!({"t":"ws","seq":1,"ms":5,"data":{"puuid":"raw-puuid","accessToken":"abc","x":"eyJabcdefgh.eyJabcdefgh.sig"}}).to_string(),
            json!({"t":"note","seq":2,"ms":9,"text":"jogando com MeuNick"}).to_string(),
        ]
        .join("\n");
        let r = verify_text(&text, &["meunick".into()]);
        assert!(!r.ok());
        let all = r.findings.join("\n");
        assert!(all.contains("puuid"));
        assert!(all.contains("accessToken"));
        assert!(all.contains("JWT"));
        assert!(all.contains("termo proibido"));
        assert!(
            !all.contains("raw-puuid"),
            "o relatório não pode vazar o valor"
        );
        assert!(r.warnings.iter().any(|w| w.contains("end")));
    }

    #[test]
    fn redactor_output_passes_the_gate() {
        let mut red = Redactor::with_key([3u8; 32]);
        let data = red.redact(&json!({
            "puuid": "0123abcd-0000-1111-2222-333344445555",
            "summonerId": 1234567,
            "gameName": "Nappy",
            "chatDetails": {"multiUserChatPassword": "pw", "multiUserChatId": "x@champ-select.pvp.net"},
            "free": "token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln"
        }));
        let text = [
            json!({"t":"meta","seq":0,"ms":0}).to_string(),
            json!({"t":"ws","seq":1,"ms":1,"data":data}).to_string(),
            json!({"t":"end","seq":2,"ms":2}).to_string(),
        ]
        .join("\n");
        let r = verify_text(&text, &["Nappy".into()]);
        assert!(r.ok(), "{:#?}", r.findings);
        assert!(r.warnings.is_empty(), "{:#?}", r.warnings);
    }
}
