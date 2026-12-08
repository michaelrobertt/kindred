//! Laço de gravação: WebSocket + snapshots REST + anotações, tudo em JSONL.
//!
//! Cada linha é um objeto com `t` (tipo), `seq` (ordem de escrita) e `ms`
//! (milissegundos monotônicos desde o início). Tipos:
//! - `meta`: cabeçalho (rótulo, versão da política de redação, opções).
//! - `client`: a cada conexão; build e região da LCU, protocolo do handshake.
//! - `ws`: evento `[8, topic, {uri, eventType, data}]` dentro da allowlist.
//! - `wamp`: qualquer outro frame WAMP (welcome, erros), redigido.
//! - `snap`: GET periódico, gravado só quando o corpo muda (verdade de
//!   referência para conferir se os deltas do WebSocket batem com o REST).
//! - `note`: o que você digitou no console durante a captura.
//! - `disconnect` / `waiting`: buracos na captura, explícitos.
//! - `end`: contagens, formas de URI descartadas e estatísticas de redação.
//!
//! Nada bruto vai para o disco: todo payload passa pelo `Redactor` antes.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tungstenite::Message;

use crate::lcu::Target;
use crate::redact::{Redactor, POLICY_VERSION};

pub const DEFAULT_PREFIXES: &[&str] = &[
    "/lol-champ-select/",
    "/lol-champ-select-legacy/",
    "/lol-lobby-team-builder/",
    "/lol-gameflow/",
    "/lol-lobby/",
    "/lol-matchmaking/",
];

pub const DEFAULT_SNAPSHOTS: &[&str] = &[
    "/lol-gameflow/v1/gameflow-phase",
    "/lol-champ-select/v1/session",
];

pub struct Options {
    pub label: String,
    pub out_dir: PathBuf,
    pub topics: Vec<String>,
    pub prefixes: Vec<String>,
    pub snapshot_paths: Vec<String>,
    pub snapshot_every: Option<Duration>,
    pub subprotocol: bool,
    pub stop_after: Option<Duration>,
    pub notes: Option<Receiver<String>>,
}

impl Options {
    pub fn new(label: &str, out_dir: &Path) -> Self {
        Self {
            label: sanitize_label(label),
            out_dir: out_dir.to_path_buf(),
            topics: vec!["OnJsonApiEvent".to_owned()],
            prefixes: DEFAULT_PREFIXES.iter().map(|s| s.to_string()).collect(),
            snapshot_paths: DEFAULT_SNAPSHOTS.iter().map(|s| s.to_string()).collect(),
            snapshot_every: Some(Duration::from_millis(1000)),
            subprotocol: false,
            stop_after: None,
            notes: None,
        }
    }
}

struct Writer {
    out: BufWriter<File>,
    redactor: Redactor,
    start: Instant,
    seq: u64,
    counts: BTreeMap<String, u64>,
    dropped: BTreeMap<String, u64>,
}

impl Writer {
    fn emit(&mut self, kind: &str, mut body: Value) -> Result<()> {
        let obj = body.as_object_mut().expect("registro é objeto");
        let mut line = serde_json::Map::new();
        line.insert("t".into(), kind.into());
        line.insert("seq".into(), self.seq.into());
        line.insert(
            "ms".into(),
            (self.start.elapsed().as_millis() as u64).into(),
        );
        line.append(obj);
        self.seq += 1;
        serde_json::to_writer(&mut self.out, &Value::Object(line))?;
        self.out.write_all(b"\n")?;
        // Flush por linha: Ctrl+C perde no máximo o registro `end`.
        self.out.flush()?;
        Ok(())
    }
}

enum Stop {
    User,
    Timeout,
}

pub fn record(
    mut target: impl FnMut() -> Result<Target>,
    mut opts: Options,
    mut status: impl FnMut(&str),
) -> Result<PathBuf> {
    std::fs::create_dir_all(&opts.out_dir)
        .with_context(|| format!("criar {}", opts.out_dir.display()))?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let path = opts.out_dir.join(format!("{stamp}-{}.jsonl", opts.label));
    let file = File::create(&path).with_context(|| format!("criar {}", path.display()))?;
    let mut w = Writer {
        out: BufWriter::new(file),
        redactor: Redactor::new(),
        start: Instant::now(),
        seq: 0,
        counts: BTreeMap::new(),
        dropped: BTreeMap::new(),
    };
    w.emit(
        "meta",
        json!({
            "format": "kindred-lcu-capture",
            "format_version": 1,
            "recorder_version": env!("CARGO_PKG_VERSION"),
            "redaction_policy": POLICY_VERSION,
            "label": opts.label,
            "started_at": chrono::Utc::now().to_rfc3339(),
            "topics": opts.topics,
            "uri_prefixes": opts.prefixes,
            "snapshot_paths": opts.snapshot_paths,
            "snapshot_every_ms": opts.snapshot_every.map(|d| d.as_millis() as u64),
            "os": std::env::consts::OS,
        }),
    )?;

    let notes = opts.notes.take();
    let reason = 'outer: loop {
        if let Some(stop) = should_stop(&mut w, &opts, notes.as_ref())? {
            break stop;
        }
        let t = match target() {
            Ok(t) => t,
            Err(e) => {
                w.emit("waiting", json!({"why": e.to_string()}))?;
                status(&format!("aguardando o cliente: {e}"));
                if wait(&mut w, &opts, notes.as_ref(), Duration::from_secs(2))? {
                    break 'outer Stop::User;
                }
                continue;
            }
        };
        match session(&t, &mut w, &opts, notes.as_ref(), &mut status) {
            Ok(stop) => break stop,
            Err(e) => {
                w.emit("disconnect", json!({"why": e.to_string()}))?;
                status(&format!("conexão caiu: {e}; tentando de novo"));
                if wait(&mut w, &opts, notes.as_ref(), Duration::from_secs(2))? {
                    break 'outer Stop::User;
                }
            }
        }
    };

    let stats = w.redactor.stats;
    let counts = std::mem::take(&mut w.counts);
    let dropped = std::mem::take(&mut w.dropped);
    w.emit(
        "end",
        json!({
            "reason": match reason { Stop::User => "user", Stop::Timeout => "timeout" },
            "events_by_uri": counts,
            "dropped_uri_shapes": dropped,
            "redaction": {
                "secrets": stats.secrets,
                "identities": stats.identities,
                "free_text": stats.free_text,
                "pattern_hits": stats.pattern_hits,
            },
        }),
    )?;
    Ok(path)
}

/// Uma conexão. `Ok` = parada pedida; `Err` = conexão perdida.
fn session(
    t: &Target,
    w: &mut Writer,
    opts: &Options,
    notes: Option<&Receiver<String>>,
    status: &mut impl FnMut(&str),
) -> Result<Stop> {
    let http = t.http()?;
    let build = t.get(&http, "/system/v1/builds").ok();
    let region = t.get(&http, "/riotclient/region-locale").ok();
    let (mut socket, protocol) = t.websocket(opts.subprotocol)?;
    let build_version = build
        .as_ref()
        .and_then(|(_, v)| v.as_ref())
        .and_then(|v| v.get("version"))
        .cloned()
        .unwrap_or(Value::Null);
    let region_value = region
        .as_ref()
        .and_then(|(_, v)| v.as_ref())
        .map(|v| json!({"region": v.get("region"), "locale": v.get("locale")}))
        .unwrap_or(Value::Null);
    w.emit(
        "client",
        json!({
            "build": build_version,
            "region": region_value,
            "ws_protocol": protocol,
        }),
    )?;
    for topic in &opts.topics {
        socket.send(Message::text(json!([5, topic]).to_string()))?;
    }
    status("conectado; gravando (digite uma nota + Enter, ou q + Enter para parar)");

    let mut last_snap = Instant::now() - Duration::from_secs(3600);
    let mut previous: BTreeMap<String, String> = BTreeMap::new();
    loop {
        if let Some(stop) = should_stop(w, opts, notes)? {
            socket.close(None).ok();
            return Ok(stop);
        }
        if let Some(every) = opts.snapshot_every {
            if last_snap.elapsed() >= every {
                last_snap = Instant::now();
                for path in &opts.snapshot_paths {
                    snapshot(t, &http, path, w, &mut previous)?;
                }
            }
        }
        match socket.read() {
            Ok(Message::Text(text)) => handle_frame(w, opts, text.as_str())?,
            Ok(Message::Binary(bytes)) => {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    handle_frame(w, opts, text)?;
                }
            }
            Ok(Message::Close(frame)) => {
                anyhow::bail!("LCU fechou o WebSocket: {frame:?}")
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
}

fn handle_frame(w: &mut Writer, opts: &Options, text: &str) -> Result<()> {
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        *w.counts.entry("<non-json>".into()).or_default() += 1;
        return Ok(());
    };
    let opcode = frame.get(0).and_then(Value::as_i64);
    if opcode == Some(8) {
        let topic = frame.get(1).and_then(Value::as_str).unwrap_or_default();
        let payload = frame.get(2).cloned().unwrap_or(Value::Null);
        let uri = payload
            .get("uri")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if !opts.prefixes.iter().any(|p| uri.starts_with(p.as_str())) {
            let shape = w.redactor.redact_text(&uri_shape(&uri));
            *w.dropped.entry(shape).or_default() += 1;
            return Ok(());
        }
        // Dados antes da URI: IDs vistos no corpo já são trocados na URI.
        let data = w
            .redactor
            .redact(payload.get("data").unwrap_or(&Value::Null));
        let uri_r = w.redactor.redact_text(&uri);
        let topic_r = w.redactor.redact_text(topic);
        let event_type = payload.get("eventType").cloned().unwrap_or(Value::Null);
        *w.counts.entry(uri_shape(&uri_r)).or_default() += 1;
        w.emit(
            "ws",
            json!({"topic": topic_r, "uri": uri_r, "eventType": event_type, "data": data}),
        )
    } else {
        let redacted = w.redactor.redact(&frame);
        w.emit("wamp", json!({"opcode": opcode, "frame": redacted}))
    }
}

fn snapshot(
    t: &Target,
    http: &reqwest::blocking::Client,
    path: &str,
    w: &mut Writer,
    previous: &mut BTreeMap<String, String>,
) -> Result<()> {
    // Falha de snapshot não derruba a captura: o WebSocket é a fonte
    // principal, e um GET lento vira um registro explícito.
    let (status, body, error) = match t.get(http, path) {
        Ok((s, b)) => (s, b, None),
        Err(e) => (0, None, Some(format!("{e:#}"))),
    };
    let key = format!(
        "{status}:{}:{}",
        body.as_ref().map(Value::to_string).unwrap_or_default(),
        error.as_deref().unwrap_or_default()
    );
    if previous.get(path) == Some(&key) {
        return Ok(());
    }
    previous.insert(path.to_owned(), key);
    let data = body.map(|b| w.redactor.redact(&b)).unwrap_or(Value::Null);
    let uri = w.redactor.redact_text(path);
    let error = error.map(|e| w.redactor.redact_text(&e));
    w.emit(
        "snap",
        json!({"uri": uri, "status": status, "data": data, "error": error}),
    )
}

fn should_stop(
    w: &mut Writer,
    opts: &Options,
    notes: Option<&Receiver<String>>,
) -> Result<Option<Stop>> {
    if let Some(rx) = notes {
        while let Ok(line) = rx.try_recv() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if matches!(line, "q" | "quit" | "sair") {
                return Ok(Some(Stop::User));
            }
            // A nota é sua, mas passa pelos detectores de padrão mesmo assim.
            let text = w.redactor.redact_text(line);
            w.emit("note", json!({"text": text}))?;
        }
    }
    if let Some(limit) = opts.stop_after {
        if w.start.elapsed() >= limit {
            return Ok(Some(Stop::Timeout));
        }
    }
    Ok(None)
}

/// Espera ouvindo notas; `true` se o usuário pediu para parar.
fn wait(
    w: &mut Writer,
    opts: &Options,
    notes: Option<&Receiver<String>>,
    total: Duration,
) -> Result<bool> {
    let until = Instant::now() + total;
    while Instant::now() < until {
        match should_stop(w, opts, notes)? {
            Some(Stop::User) => return Ok(true),
            Some(Stop::Timeout) => return Ok(true),
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    Ok(false)
}

/// Forma da URI sem IDs: segmentos com dígitos (4+ chars) ou longos viram `{id}`.
pub fn uri_shape(uri: &str) -> String {
    uri.split('/')
        .map(|seg| {
            let has_digit = seg.chars().any(|c| c.is_ascii_digit());
            if (has_digit && seg.len() >= 4) || seg.len() >= 24 || seg.contains('@') {
                "{id}"
            } else {
                seg
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn sanitize_label(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let mut collapsed = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '-' && collapsed.ends_with('-') {
            continue;
        }
        collapsed.push(c);
    }
    let s = collapsed.trim_matches('-').to_owned();
    if s.is_empty() {
        "capture".to_owned()
    } else {
        s.chars().take(48).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_hide_ids() {
        assert_eq!(
            uri_shape("/lol-summoner/v1/summoners/123456789"),
            "/lol-summoner/v1/summoners/{id}"
        );
        assert_eq!(
            uri_shape("/lol-chat/v1/conversations/abc@champ-select.pvp.net/messages"),
            "/lol-chat/v1/conversations/{id}/messages"
        );
        assert_eq!(
            uri_shape("/lol-champ-select/v1/session/actions/12"),
            "/lol-champ-select/v1/session/actions/12"
        );
    }

    #[test]
    fn labels_are_safe_file_names() {
        assert_eq!(sanitize_label("Draft / Autofill #1"), "draft-autofill-1");
        assert_eq!(sanitize_label("../.."), "capture");
    }
}
