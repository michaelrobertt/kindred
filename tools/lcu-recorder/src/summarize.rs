//! Linha do tempo legível de uma captura, para conferir contra o que você
//! viu na tela e contra as notas digitadas durante a partida.
//!
//! Também mede a consistência WebSocket x REST: para cada snapshot de
//! `/lol-champ-select/v1/session`, compara com o último estado vindo do
//! WebSocket (ignorando `timer`). Se o WebSocket não reproduz o REST, o
//! app não pode trocar o polling por eventos sem perder estado.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::Value;

pub const SESSION: &str = "/lol-champ-select/v1/session";

#[derive(Debug, Default)]
pub struct Summary {
    pub timeline: Vec<String>,
    pub events_by_uri: BTreeMap<String, u64>,
    pub session_events: u64,
    pub snapshots_compared: u64,
    pub snapshots_matching: u64,
    pub snapshot_mismatch_keys: BTreeMap<String, u64>,
    pub phases_seen: Vec<String>,
    pub queue_ids: Vec<i64>,
    pub trades_seen: u64,
    pub bench_seen: bool,
    pub max_gap_ms: u64,
}

impl Summary {
    pub fn render(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "== linha do tempo ==");
        for line in &self.timeline {
            let _ = writeln!(s, "{line}");
        }
        let _ = writeln!(s, "\n== resumo ==");
        let _ = writeln!(s, "fases do gameflow: {}", self.phases_seen.join(" -> "));
        let _ = writeln!(s, "filas (queueId): {:?}", self.queue_ids);
        let _ = writeln!(
            s,
            "eventos de sessão do champ select: {}",
            self.session_events
        );
        let _ = writeln!(s, "trocas (trades) observadas: {}", self.trades_seen);
        let _ = writeln!(s, "banco do ARAM visto: {}", self.bench_seen);
        let _ = writeln!(s, "maior intervalo entre registros: {} ms", self.max_gap_ms);
        let _ = writeln!(
            s,
            "WebSocket x REST: {}/{} snapshots batem",
            self.snapshots_matching, self.snapshots_compared
        );
        for (k, n) in &self.snapshot_mismatch_keys {
            let _ = writeln!(s, "  divergência em `{k}`: {n}x");
        }
        let _ = writeln!(s, "\n== eventos por URI ==");
        for (uri, n) in &self.events_by_uri {
            let _ = writeln!(s, "{n:>6}  {uri}");
        }
        s
    }
}

pub fn summarize(text: &str) -> Summary {
    let mut sum = Summary::default();
    // (ms, estado) de cada sessão vinda do WebSocket e de cada snapshot.
    let mut ws_states: Vec<(u64, Value)> = Vec::new();
    let mut snaps: Vec<(u64, Value)> = Vec::new();
    let mut prev_session: Option<Value> = None;
    let mut last_phase = String::new();
    let mut ready_state = String::new();
    let mut last_ms = 0u64;
    for line in text.lines() {
        let Ok(rec) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let ms = rec.get("ms").and_then(Value::as_u64).unwrap_or(0);
        sum.max_gap_ms = sum.max_gap_ms.max(ms.saturating_sub(last_ms));
        last_ms = ms;
        let t = rec.get("t").and_then(Value::as_str).unwrap_or_default();
        let stamp = format!("{:>7.1}s", ms as f64 / 1000.0);
        match t {
            "meta" => sum.timeline.push(format!(
                "{stamp}  captura `{}`",
                rec.get("label").and_then(Value::as_str).unwrap_or("?")
            )),
            "client" => sum.timeline.push(format!(
                "{stamp}  conectado, build {}",
                rec.get("build").map(Value::to_string).unwrap_or_default()
            )),
            "note" => sum.timeline.push(format!(
                "{stamp}  NOTA: {}",
                rec.get("text").and_then(Value::as_str).unwrap_or_default()
            )),
            "disconnect" | "waiting" => sum.timeline.push(format!(
                "{stamp}  [{t}] {}",
                rec.get("why").and_then(Value::as_str).unwrap_or_default()
            )),
            "ws" => {
                let uri = rec.get("uri").and_then(Value::as_str).unwrap_or_default();
                let ev = rec
                    .get("eventType")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let data = rec.get("data").cloned().unwrap_or(Value::Null);
                *sum.events_by_uri
                    .entry(crate::record::uri_shape(uri))
                    .or_default() += 1;
                if uri == "/lol-gameflow/v1/gameflow-phase" {
                    if let Some(p) = data.as_str() {
                        if p != last_phase {
                            sum.timeline.push(format!("{stamp}  gameflow: {p}"));
                            sum.phases_seen.push(p.to_owned());
                            last_phase = p.to_owned();
                        }
                    }
                } else if uri == "/lol-gameflow/v1/session" {
                    if let Some(q) = data.pointer("/gameData/queue/id").and_then(Value::as_i64) {
                        if !sum.queue_ids.contains(&q) {
                            sum.queue_ids.push(q);
                            sum.timeline.push(format!("{stamp}  fila queueId={q}"));
                        }
                    }
                } else if uri == "/lol-matchmaking/v1/ready-check" {
                    let state = format!(
                        "{}/{}",
                        data.get("state").and_then(Value::as_str).unwrap_or("-"),
                        data.get("playerResponse")
                            .and_then(Value::as_str)
                            .unwrap_or("-")
                    );
                    if state != ready_state {
                        sum.timeline.push(format!("{stamp}  ready-check {state}"));
                        ready_state = state;
                    }
                } else if uri == SESSION {
                    sum.session_events += 1;
                    if ev == "Delete" {
                        sum.timeline
                            .push(format!("{stamp}  champ select encerrado (Delete)"));
                        ws_states.push((ms, Value::Null));
                        prev_session = None;
                        continue;
                    }
                    diff_session(prev_session.as_ref(), &data, &stamp, &mut sum);
                    prev_session = Some(data.clone());
                    ws_states.push((ms, data));
                }
            }
            "snap" => {
                let uri = rec.get("uri").and_then(Value::as_str).unwrap_or_default();
                let status = rec.get("status").and_then(Value::as_u64).unwrap_or(0);
                if uri == SESSION && status == 200 {
                    snaps.push((ms, rec.get("data").cloned().unwrap_or(Value::Null)));
                }
            }
            "end" => sum.timeline.push(format!(
                "{stamp}  fim ({})",
                rec.get("reason").and_then(Value::as_str).unwrap_or("?")
            )),
            _ => {}
        }
    }
    compare_snapshots(&ws_states, &snaps, &mut sum);
    sum
}

/// Snapshot e evento chegam por canais diferentes e podem se cruzar, então
/// um snapshot "bate" se for igual ao último estado do WebSocket antes dele
/// ou a algum estado do WebSocket a até `RACE_MS` de distância.
const RACE_MS: u64 = 1500;

fn compare_snapshots(ws: &[(u64, Value)], snaps: &[(u64, Value)], sum: &mut Summary) {
    for (ms, snap) in snaps {
        sum.snapshots_compared += 1;
        let latest_before = ws.iter().rev().find(|(t, _)| t <= ms);
        let near = ws.iter().filter(|(t, _)| t.abs_diff(*ms) <= RACE_MS);
        let candidates: Vec<&Value> = latest_before
            .map(|(_, v)| v)
            .into_iter()
            .chain(near.map(|(_, v)| v))
            .collect();
        if candidates.is_empty() {
            *sum.snapshot_mismatch_keys
                .entry("<sem estado do WebSocket por perto>".into())
                .or_default() += 1;
            continue;
        }
        let best = candidates
            .iter()
            .map(|c| differing_keys(c, snap))
            .min_by_key(Vec::len)
            .unwrap_or_default();
        if best.is_empty() {
            sum.snapshots_matching += 1;
        } else {
            for k in best {
                *sum.snapshot_mismatch_keys.entry(k).or_default() += 1;
            }
        }
    }
}

fn differing_keys(a: &Value, b: &Value) -> Vec<String> {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return if a == b {
            vec![]
        } else {
            vec!["<raiz>".into()]
        };
    };
    let mut keys: Vec<String> = a
        .keys()
        .chain(b.keys())
        .filter(|k| k.as_str() != "timer")
        .filter(|k| a.get(k.as_str()) != b.get(k.as_str()))
        .cloned()
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

fn actions(session: &Value) -> BTreeMap<i64, Value> {
    let mut out = BTreeMap::new();
    if let Some(groups) = session.get("actions").and_then(Value::as_array) {
        for group in groups {
            for a in group.as_array().into_iter().flatten() {
                if let Some(id) = a.get("id").and_then(Value::as_i64) {
                    out.insert(id, a.clone());
                }
            }
        }
    }
    out
}

fn diff_session(prev: Option<&Value>, cur: &Value, stamp: &str, sum: &mut Summary) {
    let local = cur
        .get("localPlayerCellId")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    if prev.is_none() {
        let ally = cur
            .get("myTeam")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let enemy = cur
            .get("theirTeam")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        let n_actions = actions(cur).len();
        sum.timeline.push(format!(
            "{stamp}  champ select: célula local {local}, {ally}x{enemy} jogadores, {n_actions} ações, \
             allowReroll={}, benchEnabled={}",
            cur.get("allowRerolling").map(Value::to_string).unwrap_or("-".into()),
            cur.get("benchEnabled").map(Value::to_string).unwrap_or("-".into()),
        ));
        if let Some(me) = cur.get("myTeam").and_then(Value::as_array).and_then(|t| {
            t.iter()
                .find(|m| m.get("cellId").and_then(Value::as_i64) == Some(local))
        }) {
            sum.timeline.push(format!(
                "{stamp}  eu: posição `{}`",
                me.get("assignedPosition")
                    .and_then(Value::as_str)
                    .unwrap_or("")
            ));
        }
    }
    let phase = |s: &Value| {
        s.pointer("/timer/phase")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let cur_phase = phase(cur);
    if prev.and_then(phase) != cur_phase {
        sum.timeline.push(format!(
            "{stamp}  fase do timer: {} ({} ms)",
            cur_phase.unwrap_or_default(),
            cur.pointer("/timer/adjustedTimeLeftInPhase")
                .map(Value::to_string)
                .unwrap_or_default()
        ));
    }
    let before = prev.map(actions).unwrap_or_default();
    for (id, a) in actions(cur) {
        let fmt = |a: &Value| {
            format!(
                "{} champ={} inProgress={} completed={}",
                a.get("type").and_then(Value::as_str).unwrap_or("?"),
                a.get("championId")
                    .map(Value::to_string)
                    .unwrap_or_default(),
                a.get("isInProgress")
                    .map(Value::to_string)
                    .unwrap_or_default(),
                a.get("completed").map(Value::to_string).unwrap_or_default(),
            )
        };
        let now = fmt(&a);
        if before.get(&id).map(fmt).as_deref() != Some(now.as_str()) {
            let cell = a.get("actorCellId").and_then(Value::as_i64).unwrap_or(-1);
            let mine = if cell == local { " (EU)" } else { "" };
            sum.timeline
                .push(format!("{stamp}  ação {id} célula {cell}{mine}: {now}"));
        }
    }
    let list = |s: Option<&Value>, key: &str| s.and_then(|s| s.get(key)).cloned();
    let trades = list(Some(cur), "trades");
    if trades != list(prev, "trades") {
        if let Some(arr) = trades.as_ref().and_then(Value::as_array) {
            let states: Vec<String> = arr
                .iter()
                .map(|t| {
                    format!(
                        "célula {}={}",
                        t.get("cellId").map(Value::to_string).unwrap_or_default(),
                        t.get("state").and_then(Value::as_str).unwrap_or("?")
                    )
                })
                .collect();
            if arr.iter().any(|t| {
                t.get("state")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s != "AVAILABLE" && s != "INVALID")
            }) {
                sum.trades_seen += 1;
            }
            sum.timeline
                .push(format!("{stamp}  trades: {}", states.join(", ")));
        }
    }
    let bench = list(Some(cur), "benchChampions");
    if bench != list(prev, "benchChampions") {
        if let Some(arr) = bench.as_ref().and_then(Value::as_array) {
            if !arr.is_empty() {
                sum.bench_seen = true;
            }
            let ids: Vec<String> = arr
                .iter()
                .map(|b| {
                    b.get("championId")
                        .map(Value::to_string)
                        .unwrap_or_default()
                })
                .collect();
            sum.timeline
                .push(format!("{stamp}  banco: [{}]", ids.join(", ")));
        }
    }
    for member in cur
        .get("myTeam")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let cell = member.get("cellId").and_then(Value::as_i64).unwrap_or(-1);
        let pick = |m: &Value| {
            (
                m.get("championId").cloned(),
                m.get("championPickIntent").cloned(),
            )
        };
        let old = prev
            .and_then(|p| p.get("myTeam"))
            .and_then(Value::as_array)
            .and_then(|t| {
                t.iter()
                    .find(|m| m.get("cellId").and_then(Value::as_i64) == Some(cell))
            })
            .map(pick);
        let now = pick(member);
        if old.as_ref() != Some(&now) && prev.is_some() {
            let mine = if cell == local { " (EU)" } else { "" };
            sum.timeline.push(format!(
                "{stamp}  aliado célula {cell}{mine}: champ={} intent={}",
                now.0.map(|v| v.to_string()).unwrap_or_default(),
                now.1.map(|v| v.to_string()).unwrap_or_default()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn timeline_tracks_phases_actions_and_consistency() {
        let s1 = json!({"localPlayerCellId": 1, "myTeam": [{"cellId": 1, "championId": 0, "assignedPosition": "jungle"}],
            "theirTeam": [], "actions": [[{"id": 1, "actorCellId": 1, "type": "pick", "championId": 0, "isInProgress": true, "completed": false}]],
            "timer": {"phase": "BAN_PICK", "adjustedTimeLeftInPhase": 30000}});
        let mut s2 = s1.clone();
        s2["actions"][0][0]["championId"] = json!(64);
        s2["actions"][0][0]["completed"] = json!(true);
        s2["myTeam"][0]["championId"] = json!(64);
        let mut snap = s2.clone();
        snap["timer"]["adjustedTimeLeftInPhase"] = json!(1);
        let lines = [
            json!({"t":"meta","seq":0,"ms":0,"label":"draft"}),
            json!({"t":"ws","seq":1,"ms":100,"uri":"/lol-gameflow/v1/gameflow-phase","eventType":"Update","data":"ChampSelect"}),
            json!({"t":"ws","seq":2,"ms":200,"uri":SESSION,"eventType":"Create","data":s1}),
            json!({"t":"note","seq":3,"ms":250,"text":"travei o lee"}),
            json!({"t":"ws","seq":4,"ms":300,"uri":SESSION,"eventType":"Update","data":s2}),
            json!({"t":"snap","seq":5,"ms":400,"uri":SESSION,"status":200,"data":snap}),
            json!({"t":"ws","seq":6,"ms":500,"uri":SESSION,"eventType":"Delete","data":null}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
        let sum = summarize(&lines);
        let text = sum.render();
        assert!(text.contains("gameflow: ChampSelect"), "{text}");
        assert!(
            text.contains("ação 1 célula 1 (EU): pick champ=64"),
            "{text}"
        );
        assert!(text.contains("NOTA: travei o lee"));
        assert!(text.contains("encerrado (Delete)"));
        assert_eq!(sum.snapshots_compared, 1);
        assert_eq!(sum.snapshots_matching, 1, "timer é ignorado na comparação");
        assert_eq!(sum.session_events, 3);
    }
}
