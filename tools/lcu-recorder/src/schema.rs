//! Confere os objetos capturados contra o esquema que a LCU declara.
//!
//! O formato exato de `/help?format=Full` não é documentado pela Riot, então
//! o índice é tolerante: qualquer objeto com `name` (string) e `fields`
//! (lista de objetos com `name`) conta como tipo. Para cada objeto
//! capturado, escolhemos o tipo declarado com maior sobreposição de campos
//! e reportamos o que diverge. É uma referência externa ao app e a mim:
//! o contrato vem da própria build instalada.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct DeclaredType {
    pub name: String,
    pub fields: BTreeSet<String>,
}

pub fn index_types(help: &Value) -> Vec<DeclaredType> {
    let mut out = Vec::new();
    collect(help, &mut out);
    out
}

fn collect(v: &Value, out: &mut Vec<DeclaredType>) {
    match v {
        Value::Object(map) => {
            if let (Some(Value::String(name)), Some(Value::Array(fields))) =
                (map.get("name"), map.get("fields"))
            {
                let names: BTreeSet<String> = fields
                    .iter()
                    .filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_owned))
                    .collect();
                if !names.is_empty() {
                    out.push(DeclaredType {
                        name: name.clone(),
                        fields: names,
                    });
                }
            }
            for child in map.values() {
                collect(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| collect(i, out)),
        _ => {}
    }
}

pub fn event_names(help: &Value) -> Vec<String> {
    let mut out = BTreeSet::new();
    find_strings(help, &mut out);
    out.into_iter().collect()
}

fn find_strings(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) if s.starts_with("OnJsonApiEvent") => {
            out.insert(s.clone());
        }
        Value::Object(map) => {
            for (k, child) in map {
                if k.starts_with("OnJsonApiEvent") {
                    out.insert(k.clone());
                }
                find_strings(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| find_strings(i, out)),
        _ => {}
    }
}

/// Campos observados por "caminho de objeto" (`$`, `$.myTeam[]`, ...).
pub fn observed_shapes(objects: &[Value]) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for o in objects {
        shape(o, "$", &mut out);
    }
    out
}

fn shape(v: &Value, path: &str, out: &mut BTreeMap<String, BTreeSet<String>>) {
    match v {
        Value::Object(map) => {
            let entry = out.entry(path.to_owned()).or_default();
            entry.extend(map.keys().cloned());
            for (k, child) in map {
                shape(child, &format!("{path}.{k}"), out);
            }
        }
        Value::Array(items) => {
            for i in items {
                shape(i, &format!("{path}[]"), out);
            }
        }
        _ => {}
    }
}

pub fn best_match<'a>(
    fields: &BTreeSet<String>,
    types: &'a [DeclaredType],
) -> Option<(&'a DeclaredType, f64)> {
    types
        .iter()
        .map(|t| {
            let inter = t.fields.intersection(fields).count() as f64;
            let union = t.fields.union(fields).count() as f64;
            (t, if union == 0.0 { 0.0 } else { inter / union })
        })
        .filter(|(_, score)| *score > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn check(capture: &str, help: &Value, uri: &str) -> String {
    let mut objects = Vec::new();
    for line in capture.lines() {
        let Ok(rec) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let t = rec.get("t").and_then(Value::as_str).unwrap_or_default();
        if !matches!(t, "ws" | "snap") || rec.get("uri").and_then(Value::as_str) != Some(uri) {
            continue;
        }
        if let Some(d) = rec.get("data").filter(|d| d.is_object()) {
            objects.push(d.clone());
        }
    }
    let types = index_types(help);
    let mut s = String::new();
    let _ = writeln!(
        s,
        "{} objetos de `{uri}` na captura; {} tipos declarados no esquema",
        objects.len(),
        types.len()
    );
    let events: Vec<String> = event_names(help)
        .into_iter()
        .filter(|e| e.contains("champ-select") || e.contains("champ_select"))
        .collect();
    let _ = writeln!(s, "eventos de champ select declarados: {}", events.len());
    for e in &events {
        let _ = writeln!(s, "  {e}");
    }
    if types.is_empty() {
        let _ = writeln!(
            s,
            "nenhum tipo reconhecido: o formato do /help mudou; abra o arquivo e ajuste index_types"
        );
        return s;
    }
    for (path, fields) in observed_shapes(&objects) {
        match best_match(&fields, &types) {
            None => {
                let _ = writeln!(s, "\n{path}: nenhum tipo declarado parecido");
            }
            Some((t, score)) => {
                let extra: Vec<_> = fields.difference(&t.fields).cloned().collect();
                let missing: Vec<_> = t.fields.difference(&fields).cloned().collect();
                let _ = writeln!(s, "\n{path} ≈ {} (similaridade {:.2})", t.name, score);
                if !extra.is_empty() {
                    let _ = writeln!(s, "  vistos mas não declarados: {}", extra.join(", "));
                }
                if !missing.is_empty() {
                    let _ = writeln!(s, "  declarados mas nunca vistos: {}", missing.join(", "));
                }
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_declared_types_tolerantly() {
        let help = json!({
            "types": [
                {"name": "LolChampSelectChampSelectSession", "fields": [
                    {"name": "actions"}, {"name": "localPlayerCellId"}, {"name": "myTeam"}, {"name": "benchChampions"}
                ]},
                {"name": "LolChampSelectChampSelectPlayerSelection", "fields": [
                    {"name": "cellId"}, {"name": "championId"}, {"name": "assignedPosition"}
                ]}
            ],
            "events": [{"name": "OnJsonApiEvent_lol-champ-select_v1_session"}]
        });
        let capture = json!({"t":"ws","uri":"/lol-champ-select/v1/session","data":{
            "actions": [], "localPlayerCellId": 0, "myTeam": [{"cellId": 0, "championId": 1, "assignedPosition": "", "newField": 1}]
        }}).to_string();
        let out = check(&capture, &help, "/lol-champ-select/v1/session");
        assert!(
            out.contains("$ ≈ LolChampSelectChampSelectSession"),
            "{out}"
        );
        assert!(
            out.contains("declarados mas nunca vistos: benchChampions"),
            "{out}"
        );
        assert!(
            out.contains("$.myTeam[] ≈ LolChampSelectChampSelectPlayerSelection"),
            "{out}"
        );
        assert!(out.contains("vistos mas não declarados: newField"), "{out}");
        assert!(out.contains("OnJsonApiEvent_lol-champ-select_v1_session"));
    }
}
