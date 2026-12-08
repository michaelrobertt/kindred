//! Exporta uma captura para o formato "um frame WAMP por linha", como a
//! LCU envia: `[8, topic, {"data", "eventType", "uri"}]`. É o que os testes
//! de replay do motor de automação leem. A primeira linha é um objeto de
//! metadados (não é frame, então leitores de frames a ignoram).

use serde_json::{json, Value};

pub fn export(capture: &str) -> String {
    let mut out = String::new();
    let mut meta = serde_json::Map::new();
    let mut frames = Vec::new();
    for line in capture.lines() {
        let Ok(rec) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match rec.get("t").and_then(Value::as_str) {
            Some("meta") => {
                for k in [
                    "label",
                    "started_at",
                    "redaction_policy",
                    "recorder_version",
                ] {
                    if let Some(v) = rec.get(k) {
                        meta.insert(k.to_owned(), v.clone());
                    }
                }
            }
            Some("client") => {
                meta.entry("build")
                    .or_insert(rec.get("build").cloned().unwrap_or(Value::Null));
            }
            Some("ws") => frames.push(json!([
                8,
                rec.get("topic").cloned().unwrap_or_else(|| json!("OnJsonApiEvent")),
                {
                    "data": rec.get("data").cloned().unwrap_or(Value::Null),
                    "eventType": rec.get("eventType").cloned().unwrap_or(Value::Null),
                    "uri": rec.get("uri").cloned().unwrap_or(Value::Null),
                }
            ])),
            _ => {}
        }
    }
    out.push_str(&json!({ "kindred_capture_meta": meta }).to_string());
    out.push('\n');
    for f in frames {
        out.push_str(&f.to_string());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_only_ws_records_as_frames() {
        let capture = [
            json!({"t":"meta","seq":0,"ms":0,"label":"draft","redaction_policy":1}),
            json!({"t":"client","seq":1,"ms":1,"build":"16.24"}),
            json!({"t":"ws","seq":2,"ms":2,"topic":"OnJsonApiEvent","uri":"/lol-champ-select/v1/session","eventType":"Update","data":{"localPlayerCellId":1}}),
            json!({"t":"snap","seq":3,"ms":3,"uri":"/lol-champ-select/v1/session","status":200,"data":{}}),
            json!({"t":"note","seq":4,"ms":4,"text":"x"}),
        ]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
        let out = export(&capture);
        let lines: Vec<Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["kindred_capture_meta"]["build"], "16.24");
        assert_eq!(lines[1][0], 8);
        assert_eq!(lines[1][2]["uri"], "/lol-champ-select/v1/session");
        assert_eq!(lines[1][2]["data"]["localPlayerCellId"], 1);
    }
}
