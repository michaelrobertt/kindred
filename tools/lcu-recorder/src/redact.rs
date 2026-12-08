//! Redação de payloads da LCU antes de qualquer byte tocar o disco.
//!
//! Três regras, nesta ordem:
//! 1. Chaves de segredo (senha, token, JWT, cookie...) viram `"<redacted>"`.
//! 2. Chaves de identidade (puuid, summonerId, gameName...) viram um
//!    pseudônimo HMAC estável *dentro da gravação* e do mesmo tipo JSON
//!    (número continua número, `0` continua `0`, `""` continua `""`). Assim
//!    o parser do app enxerga a mesma forma de dado e eventos diferentes do
//!    mesmo jogador continuam correlacionáveis.
//! 3. Qualquer outra string passa por detectores de padrão (JWT, UUID,
//!    blobs longos, JIDs `@pvp.net`) e por substituição de valores já
//!    pseudonimizados (pega IDs dentro de URIs como
//!    `/lol-summoner/v1/summoners/123456789`).
//!
//! A chave do HMAC é aleatória por gravação e nunca é escrita: o
//! pseudônimo não pode ser revertido nem cruzado entre duas gravações.

use std::collections::BTreeMap;

use hmac::{Hmac, Mac};
use rand::RngCore;
use regex::Regex;
use serde_json::{Map, Value};
use sha2::Sha256;

pub const POLICY_VERSION: u32 = 1;
pub const REDACTED: &str = "<redacted>";
pub const PSEUDONYM_PREFIX: &str = "pz-";

/// Fragmentos que, presentes no nome normalizado da chave, marcam segredo.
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

/// Nomes normalizados (minúsculo, só alfanumérico) que identificam pessoas.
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
    "gameid",
    "reportgameid",
    "partyid",
    "lobbyid",
    "invitationid",
    "fromsummonerid",
    "tosummonerid",
    "requesterpuuid",
    "responderpuuid",
    "frompuuid",
    "topuuid",
];

/// Chaves de texto livre escrito por pessoas.
const FREE_TEXT_KEYS: &[&str] = &[
    "statusmessage",
    "body",
    "message",
    "chatmessage",
    "lobbyname",
    "customlobbyname",
    "note",
];

/// `name` é genérico demais (fila, mapa, campeão). Só é identidade dentro
/// de objetos que carregam também algum ID de jogador.
const PLAYERISH_SIBLINGS: &[&str] = &[
    "puuid",
    "summonerid",
    "accountid",
    "gamename",
    "pid",
    "playerid",
];

pub struct Redactor {
    key: [u8; 32],
    jwt: Regex,
    uuid: Regex,
    blob: Regex,
    jid: Regex,
    /// valor bruto -> pseudônimo (string). Só para substituição em texto.
    seen: BTreeMap<String, String>,
    pub stats: RedactionStats,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RedactionStats {
    pub secrets: u64,
    pub identities: u64,
    pub free_text: u64,
    pub pattern_hits: u64,
}

impl Default for Redactor {
    fn default() -> Self {
        Self::new()
    }
}

impl Redactor {
    pub fn new() -> Self {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        Self::with_key(key)
    }

    /// Chave fixa só para testes determinísticos.
    pub fn with_key(key: [u8; 32]) -> Self {
        Self {
            key,
            jwt: Regex::new(r"eyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]*").unwrap(),
            uuid: Regex::new(
                r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
            )
            .unwrap(),
            // 32+ caracteres sem separador: puuids (78), tokens opacos, hashes.
            blob: Regex::new(r"[A-Za-z0-9_+=-]{32,}").unwrap(),
            jid: Regex::new(r"[A-Za-z0-9._-]+@[A-Za-z0-9.-]*pvp\.net").unwrap(),
            seen: BTreeMap::new(),
            stats: RedactionStats::default(),
        }
    }

    pub fn redact(&mut self, value: &Value) -> Value {
        self.walk(value, Mode::Normal)
    }

    /// Só os detectores de padrão, sem regras de chave (para o esquema).
    pub fn scrub_patterns(&mut self, value: &Value) -> Value {
        match value {
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), self.scrub_patterns(v)))
                    .collect(),
            ),
            Value::Array(items) => {
                Value::Array(items.iter().map(|v| self.scrub_patterns(v)).collect())
            }
            Value::String(s) => Value::String(self.scrub(s)),
            other => other.clone(),
        }
    }

    /// Redige uma string solta (ex.: a `uri` do evento).
    pub fn redact_text(&mut self, text: &str) -> String {
        self.scrub(text)
    }

    fn walk(&mut self, value: &Value, mode: Mode) -> Value {
        match value {
            Value::Object(map) => Value::Object(self.walk_object(map, mode)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.walk(v, mode)).collect()),
            Value::String(s) => match mode {
                Mode::Normal => Value::String(self.scrub(s)),
                Mode::Identity => self.pseudo_value(value),
                Mode::Secret => self.secret_value(value),
                Mode::FreeText => {
                    if s.is_empty() {
                        Value::String(String::new())
                    } else {
                        self.stats.free_text += 1;
                        Value::String(REDACTED.to_owned())
                    }
                }
            },
            Value::Number(_) => match mode {
                Mode::Identity => self.pseudo_value(value),
                Mode::Secret => self.secret_value(value),
                _ => value.clone(),
            },
            // Booleanos e null não carregam identidade: preservar a forma.
            Value::Bool(_) | Value::Null => value.clone(),
        }
    }

    fn walk_object(&mut self, map: &Map<String, Value>, inherited: Mode) -> Map<String, Value> {
        let playerish = map
            .keys()
            .any(|k| PLAYERISH_SIBLINGS.contains(&normalize(k).as_str()));
        let mut out = Map::with_capacity(map.len());
        for (key, child) in map {
            let norm = normalize(key);
            let mode = if inherited != Mode::Normal {
                inherited
            } else if SECRET_FRAGMENTS.iter().any(|f| norm.contains(f)) {
                Mode::Secret
            } else if norm == "name" {
                if playerish {
                    Mode::Identity
                } else {
                    Mode::Normal
                }
            } else if IDENTITY_KEYS.contains(&norm.as_str()) {
                Mode::Identity
            } else if FREE_TEXT_KEYS.contains(&norm.as_str()) {
                Mode::FreeText
            } else {
                Mode::Normal
            };
            out.insert(key.clone(), self.walk(child, mode));
        }
        out
    }

    fn secret_value(&mut self, value: &Value) -> Value {
        match value {
            Value::String(s) if s.is_empty() => Value::String(String::new()),
            Value::Bool(_) | Value::Null => value.clone(),
            _ => {
                self.stats.secrets += 1;
                Value::String(REDACTED.to_owned())
            }
        }
    }

    fn pseudo_value(&mut self, value: &Value) -> Value {
        match value {
            Value::String(s) => {
                if s.is_empty() {
                    return Value::String(String::new());
                }
                self.stats.identities += 1;
                Value::String(self.pseudo_str(s))
            }
            Value::Number(n) => {
                // 0 significa "vazio/bot" para a LCU: preservar a semântica.
                if let Some(i) = n.as_i64() {
                    if i == 0 {
                        return value.clone();
                    }
                    self.stats.identities += 1;
                    let p = self.pseudo_num(&i.to_string());
                    self.seen.insert(i.to_string(), p.to_string());
                    let signed = if i < 0 { -(p as i64) } else { p as i64 };
                    Value::from(signed)
                } else if let Some(u) = n.as_u64() {
                    self.stats.identities += 1;
                    let p = self.pseudo_num(&u.to_string());
                    self.seen.insert(u.to_string(), p.to_string());
                    Value::from(p)
                } else {
                    self.stats.identities += 1;
                    Value::from(0)
                }
            }
            other => other.clone(),
        }
    }

    fn mac(&self, input: &str) -> [u8; 32] {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.key).expect("hmac aceita qualquer chave");
        mac.update(input.as_bytes());
        mac.finalize().into_bytes().into()
    }

    fn pseudo_str(&mut self, raw: &str) -> String {
        if raw.starts_with(PSEUDONYM_PREFIX) || raw == REDACTED {
            return raw.to_owned();
        }
        let digest = self.mac(raw);
        let p = format!("{PSEUDONYM_PREFIX}{}", hex10(&digest));
        // Valores curtos (ex.: tagLine "BR1") são comuns demais para
        // substituir dentro de texto arbitrário sem destruir dados.
        if raw.chars().count() >= 4 {
            self.seen.insert(raw.to_owned(), p.clone());
        }
        p
    }

    /// Inteiro positivo em [1, 2^52], seguro para f64/JS e nunca 0.
    fn pseudo_num(&self, raw: &str) -> u64 {
        let d = self.mac(raw);
        let n = u64::from_be_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]);
        (n % (1u64 << 52)) + 1
    }

    /// Texto livre fora de chaves conhecidas: detectores + substituição.
    fn scrub(&mut self, s: &str) -> String {
        if s.is_empty() {
            return String::new();
        }
        let mut out = s.to_owned();
        if self.jwt.is_match(&out) {
            self.stats.pattern_hits += 1;
            out = self.jwt.replace_all(&out, REDACTED).into_owned();
        }
        for re in [self.jid.clone(), self.uuid.clone(), self.blob.clone()] {
            if !re.is_match(&out) {
                continue;
            }
            let mut replaced = String::with_capacity(out.len());
            let mut last = 0;
            for m in re.find_iter(&out) {
                replaced.push_str(&out[last..m.start()]);
                let text = m.as_str();
                if text.starts_with(PSEUDONYM_PREFIX) || text == REDACTED {
                    replaced.push_str(text);
                } else {
                    self.stats.pattern_hits += 1;
                    let p = self.pseudo_str(text);
                    replaced.push_str(&p);
                }
                last = m.end();
            }
            replaced.push_str(&out[last..]);
            out = replaced;
        }
        if !self.seen.is_empty() {
            out = self.replace_seen(&out);
        }
        out
    }

    fn replace_seen(&self, s: &str) -> String {
        let mut out = s.to_owned();
        // Mais longos primeiro para não quebrar um ID que contém outro.
        let mut keys: Vec<&String> = self.seen.keys().collect();
        keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
        for raw in keys {
            if raw.chars().all(|c| c.is_ascii_digit()) {
                out = replace_number_token(&out, raw, &self.seen[raw]);
            } else if out.contains(raw.as_str()) {
                out = out.replace(raw.as_str(), &self.seen[raw]);
            }
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Normal,
    Identity,
    Secret,
    FreeText,
}

pub fn normalize(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn hex10(d: &[u8; 32]) -> String {
    d.iter().take(5).map(|b| format!("{b:02x}")).collect()
}

/// Troca um número só quando ele aparece como token inteiro (não dentro de
/// outro número): `.../summoners/123` sim, `91234` não.
fn replace_number_token(s: &str, raw: &str, with: &str) -> String {
    if raw.len() < 6 || !s.contains(raw) {
        return s.to_owned();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(pos) = s[i..].find(raw) {
        let start = i + pos;
        let end = start + raw.len();
        let before_ok = start == 0 || !bytes[start - 1].is_ascii_digit();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_digit();
        out.push_str(&s[i..start]);
        if before_ok && after_ok {
            out.push_str(with);
        } else {
            out.push_str(raw);
        }
        i = end;
    }
    out.push_str(&s[i..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn r() -> Redactor {
        Redactor::with_key([7u8; 32])
    }

    #[test]
    fn secrets_are_removed_but_bools_survive() {
        let mut r = r();
        let out = r.redact(&json!({
            "multiUserChatPassword": "hunter2",
            "accessToken": {"token": "abc"},
            "isTokenValid": true,
            "mucJwtDto": {"jwt": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig"},
            "emptyPassword": ""
        }));
        assert_eq!(out["multiUserChatPassword"], REDACTED);
        assert_eq!(out["accessToken"]["token"], REDACTED);
        assert_eq!(out["isTokenValid"], true);
        assert_eq!(out["mucJwtDto"]["jwt"], REDACTED);
        assert_eq!(out["emptyPassword"], "");
        let text = out.to_string();
        assert!(!text.contains("hunter2"));
        assert!(!text.contains("eyJ"));
    }

    #[test]
    fn identities_keep_type_zero_and_correlation() {
        let mut r = r();
        let a = r.redact(&json!({"summonerId": 123456789, "puuid": "p-uu-id-1234", "gameName": "Nappy", "tagLine": "BR1"}));
        let b = r.redact(&json!({"summonerId": 123456789, "puuid": "p-uu-id-1234"}));
        let bot = r.redact(&json!({"summonerId": 0, "puuid": ""}));
        assert!(a["summonerId"].is_u64() || a["summonerId"].is_i64());
        assert_ne!(a["summonerId"], json!(123456789));
        assert_eq!(
            a["summonerId"], b["summonerId"],
            "mesmo jogador, mesmo pseudônimo"
        );
        assert_eq!(a["puuid"], b["puuid"]);
        assert!(a["puuid"].as_str().unwrap().starts_with(PSEUDONYM_PREFIX));
        assert!(a["gameName"]
            .as_str()
            .unwrap()
            .starts_with(PSEUDONYM_PREFIX));
        assert_eq!(bot["summonerId"], 0);
        assert_eq!(bot["puuid"], "");
        assert!(!a.to_string().contains("Nappy"));
    }

    #[test]
    fn different_recordings_do_not_correlate() {
        let mut a = Redactor::with_key([1u8; 32]);
        let mut b = Redactor::with_key([2u8; 32]);
        let v = json!({"puuid": "same-player-puuid"});
        assert_ne!(a.redact(&v), b.redact(&v));
    }

    #[test]
    fn generic_name_only_redacted_next_to_player_ids() {
        let mut r = r();
        let out = r.redact(&json!({
            "queue": {"name": "Ranked Solo/Duo"},
            "member": {"name": "SomePlayer", "summonerId": 42}
        }));
        assert_eq!(out["queue"]["name"], "Ranked Solo/Duo");
        assert!(out["member"]["name"]
            .as_str()
            .unwrap()
            .starts_with(PSEUDONYM_PREFIX));
    }

    #[test]
    fn ids_inside_uris_are_replaced_after_being_seen() {
        let mut r = r();
        let data = r.redact(&json!({"summonerId": 123456789}));
        let pseudo = data["summonerId"].to_string();
        let uri = r.redact_text("/lol-summoner/v1/summoners/123456789");
        assert_eq!(uri, format!("/lol-summoner/v1/summoners/{pseudo}"));
        // Não mexe em números que só contêm o ID como substring.
        assert_eq!(r.redact_text("x/91234567890"), "x/91234567890");
    }

    #[test]
    fn patterns_catch_unkeyed_uuids_jids_and_blobs() {
        let mut r = r();
        let puuid78 = "a".repeat(20) + &"B9_-".repeat(14) + "zz";
        let out = r.redact(&json!({
            "weird": "party 3f2504e0-4f89-11d3-9a0c-0305e82c3301 joined",
            "chat": "abc-123@br1.pvp.net",
            "blob": puuid78,
            "asset": "/lol-game-data/assets/v1/champion-icons/157.png",
            "phase": "BAN_PICK"
        }));
        let s = out.to_string();
        assert!(!s.contains("3f2504e0"));
        assert!(!s.contains("pvp.net"));
        assert!(!s.contains("B9_-B9_-"));
        assert_eq!(
            out["asset"],
            "/lol-game-data/assets/v1/champion-icons/157.png"
        );
        assert_eq!(out["phase"], "BAN_PICK");
    }

    #[test]
    fn champ_select_shape_is_preserved() {
        let mut r = r();
        let session = json!({
            "localPlayerCellId": 2,
            "gameId": 3012345678u64,
            "actions": [[{"id": 10, "actorCellId": 2, "championId": 157, "type": "pick", "completed": false, "isInProgress": true}]],
            "myTeam": [{"cellId": 2, "championId": 157, "summonerId": 98765432, "puuid": "x-y-z-w", "assignedPosition": "middle", "nameVisibilityType": "HIDDEN"}],
            "chatDetails": {"multiUserChatId": "c1-abcdef", "multiUserChatPassword": "pw"},
            "timer": {"phase": "BAN_PICK", "adjustedTimeLeftInPhase": 29000}
        });
        let out = r.redact(&session);
        assert_eq!(out["localPlayerCellId"], 2);
        assert_eq!(out["actions"], session["actions"]);
        assert_eq!(out["myTeam"][0]["championId"], 157);
        assert_eq!(out["myTeam"][0]["assignedPosition"], "middle");
        assert_eq!(out["myTeam"][0]["nameVisibilityType"], "HIDDEN");
        assert_eq!(out["timer"], session["timer"]);
        assert!(out["gameId"].is_u64());
        assert_ne!(out["gameId"], session["gameId"]);
        assert_eq!(out["chatDetails"]["multiUserChatPassword"], REDACTED);
    }
}
