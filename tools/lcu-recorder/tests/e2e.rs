//! Ponta a ponta contra uma LCU falsa em loopback: handshake com Basic
//! auth, inscrição WAMP, eventos com segredos e identidades, snapshots REST,
//! notas, e depois o portão de vazamento e o resumo sobre o arquivo final.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use base64::Engine;
use lcu_recorder::lcu::Target;
use lcu_recorder::{record, summarize, verify};
use serde_json::{json, Value};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::Message;

const PASSWORD: &str = "fake-lockfile-password";
const PUUID: &str = "11111111-2222-3333-4444-555555555555";
const NAME: &str = "NappyRealName";
const CHAT_PW: &str = "muc-secret-pw";

fn session(champion: i64, completed: bool) -> Value {
    json!({
        "gameId": 3012345678u64,
        "localPlayerCellId": 0,
        "actions": [[{"id": 1, "actorCellId": 0, "championId": champion, "type": "pick",
                      "completed": completed, "isInProgress": !completed, "isAllyAction": true}]],
        "myTeam": [{"cellId": 0, "championId": champion, "summonerId": 987654321, "puuid": PUUID,
                    "gameName": NAME, "tagLine": "BR1", "assignedPosition": "middle"}],
        "theirTeam": [],
        "chatDetails": {"multiUserChatId": "abc@champ-select.pvp.net", "multiUserChatPassword": CHAT_PW},
        "timer": {"phase": "BAN_PICK", "adjustedTimeLeftInPhase": 30000}
    })
}

fn event(uri: &str, kind: &str, data: Value) -> String {
    json!([8, "OnJsonApiEvent", {"data": data, "eventType": kind, "uri": uri}]).to_string()
}

fn serve_http(mut s: TcpStream, current: &Value) {
    let mut buf = vec![0u8; 8192];
    let n = s.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);
    let path = req.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let expected = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("riot:{PASSWORD}"))
    );
    let authed = req
        .lines()
        .any(|l| l.eq_ignore_ascii_case(&format!("authorization: {expected}")));
    let (status, body) = if !authed {
        (401, "{}".to_owned())
    } else {
        match path.as_str() {
            "/system/v1/builds" => (200, json!({"version": "16.24.123.4567"}).to_string()),
            "/riotclient/region-locale" => {
                (200, json!({"region": "BR", "locale": "pt_BR"}).to_string())
            }
            "/lol-gameflow/v1/gameflow-phase" => (200, "\"ChampSelect\"".to_owned()),
            "/lol-champ-select/v1/session" => (200, current.to_string()),
            _ => (404, "{}".to_owned()),
        }
    };
    let resp = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(resp.as_bytes()).ok();
}

fn fake_lcu() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let mut peek = [0u8; 2048];
                let n = stream.peek(&mut peek).unwrap_or(0);
                let head = String::from_utf8_lossy(&peek[..n]).to_lowercase();
                if !head.contains("upgrade: websocket") {
                    serve_http(stream, &session(64, true));
                    return;
                }
                let callback = |req: &Request, resp: Response| {
                    let auth = req
                        .headers()
                        .get("authorization")
                        .and_then(|v| v.to_str().ok());
                    let expected = format!(
                        "Basic {}",
                        base64::engine::general_purpose::STANDARD
                            .encode(format!("riot:{PASSWORD}"))
                    );
                    if auth == Some(expected.as_str()) {
                        Ok(resp)
                    } else {
                        Err(Response::builder().status(401).body(None).unwrap())
                    }
                };
                let mut ws = tungstenite::accept_hdr(stream, callback).expect("handshake");
                // Espera a inscrição antes de mandar eventos, como a LCU.
                loop {
                    match ws.read() {
                        Ok(Message::Text(t)) if t.as_str().contains("OnJsonApiEvent") => break,
                        Ok(_) => continue,
                        Err(_) => return,
                    }
                }
                let frames = [
                    event(
                        "/lol-gameflow/v1/gameflow-phase",
                        "Update",
                        json!("ChampSelect"),
                    ),
                    event("/lol-champ-select/v1/session", "Create", session(0, false)),
                    event(
                        "/lol-chat/v1/conversations/abc@champ-select.pvp.net/messages",
                        "Create",
                        json!({"body": "my secret chat", "fromId": PUUID}),
                    ),
                    event(
                        "/lol-rso-auth/v1/authorization/access-token",
                        "Update",
                        json!({"token": "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ4In0.sig"}),
                    ),
                    event("/lol-champ-select/v1/session", "Update", session(64, true)),
                    event(
                        "/lol-summoner/v1/summoners/987654321",
                        "Update",
                        json!({"puuid": PUUID}),
                    ),
                ];
                for f in frames {
                    ws.send(Message::text(f)).ok();
                    thread::sleep(Duration::from_millis(40));
                }
                // Mantém a conexão até o gravador fechar.
                while ws.read().is_ok() {}
            });
        }
    });
    port
}

#[test]
fn records_redacts_verifies_and_summarizes() {
    let port = fake_lcu();
    let dir = tempfile::tempdir().unwrap();
    let mut opts = record::Options::new("draft e2e", dir.path());
    opts.stop_after = Some(Duration::from_millis(1800));
    opts.snapshot_every = Some(Duration::from_millis(300));
    opts.prefixes.push("/lol-summoner/".into());
    let (tx, rx) = mpsc::channel();
    tx.send(format!("hovered lee, my nick is {NAME}\n"))
        .unwrap();
    opts.notes = Some(rx);
    let base = format!("http://127.0.0.1:{port}");
    let path = record::record(|| Target::new(&base, PASSWORD), opts, |_| {}).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();

    // Nada bruto no disco.
    for raw in [
        PASSWORD,
        PUUID,
        CHAT_PW,
        "987654321",
        "my secret chat",
        "eyJhbGci",
        "pvp.net",
    ] {
        assert!(!text.contains(raw), "vazou {raw:?}:\n{text}");
    }
    // A nota contém o nick: o portão com --forbid tem de pegar isso.
    let gate = verify::verify_text(&text, &[NAME.to_owned()]);
    assert!(!gate.ok(), "nota com o nick deveria falhar no --forbid");
    assert!(gate.findings.iter().all(|f| !f.contains(NAME)));
    // Sem o termo proibido, o resto do arquivo passa.
    let clean = verify::verify_text(&text, &[]);
    assert!(clean.ok(), "{:#?}\n{text}", clean.findings);
    assert!(clean.warnings.is_empty(), "{:#?}", clean.warnings);

    let lines: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["t"], "meta");
    assert_eq!(lines.last().unwrap()["t"], "end");
    let client = lines
        .iter()
        .find(|l| l["t"] == "client")
        .expect("registro client");
    assert_eq!(client["build"], "16.24.123.4567");
    // Chat e token ficaram fora da allowlist e só aparecem como forma.
    let end = lines.last().unwrap();
    let dropped = end["dropped_uri_shapes"].as_object().unwrap();
    assert!(
        dropped.contains_key("/lol-chat/v1/conversations/{id}/messages"),
        "{dropped:?}"
    );
    assert!(dropped.contains_key("/lol-rso-auth/v1/authorization/access-token"));
    // Mesmo jogador -> mesmo pseudônimo, inclusive dentro da URI.
    let sessions: Vec<&Value> = lines
        .iter()
        .filter(|l| l["t"] == "ws" && l["uri"] == summarize::SESSION)
        .collect();
    assert_eq!(sessions.len(), 2);
    let sid = &sessions[0]["data"]["myTeam"][0]["summonerId"];
    assert_eq!(sid, &sessions[1]["data"]["myTeam"][0]["summonerId"]);
    let summoner_uri = lines
        .iter()
        .find(|l| l["t"] == "ws" && l["uri"].as_str().unwrap().starts_with("/lol-summoner/"))
        .unwrap();
    assert_eq!(
        summoner_uri["uri"],
        format!("/lol-summoner/v1/summoners/{sid}")
    );
    // Forma preservada para o parser do app.
    assert_eq!(sessions[1]["data"]["actions"][0][0]["championId"], 64);
    assert!(sessions[1]["data"]["gameId"].is_u64());

    let sum = summarize::summarize(&text);
    assert!(sum.snapshots_compared >= 1);
    assert!(sum.snapshots_matching >= 1, "{}", sum.render());
    assert!(
        sum.render().contains("ação 1 célula 0 (EU): pick champ=64"),
        "{}",
        sum.render()
    );
}

#[test]
fn wrong_password_is_reported_as_waiting_not_crash() {
    let port = fake_lcu();
    let dir = tempfile::tempdir().unwrap();
    let mut opts = record::Options::new("bad-auth", dir.path());
    opts.stop_after = Some(Duration::from_millis(600));
    opts.snapshot_every = None;
    let base = format!("http://127.0.0.1:{port}");
    let path = record::record(|| Target::new(&base, "wrong"), opts, |_| {}).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("\"t\":\"disconnect\""), "{text}");
    assert!(!text.contains("wrong"), "{text}");
}
