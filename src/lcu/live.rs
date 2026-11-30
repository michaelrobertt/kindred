use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use reqwest::Method;
use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::lcu::{league_lockfile, LcuClient, Lockfile};
use crate::model::Rank;

#[derive(Debug, Clone, Serialize)]
pub struct SummonerSummary {
    pub name: String,
    pub level: u64,
    pub icon_id: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LobbySummary {
    pub queue: String,
    pub members: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChampSelectSummary {
    pub active: bool,
    pub my_champion: Option<String>,
    pub my_pick: Option<String>,
    pub my_ban: Option<String>,
    pub my_turn: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveOverview {
    pub connected: bool,
    pub phase: String,
    pub summoner: Option<SummonerSummary>,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    pub lobby: Option<LobbySummary>,
    pub champ_select: Option<ChampSelectSummary>,
    /// Endpoints opcionais que falharam ou estouraram o prazo nesta leitura.
    /// Permite à UI dizer "dados parciais" em vez de "desconectado".
    pub degraded: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChampionSummary {
    pub id: i64,
    pub name: String,
    pub title: String,
    pub mastery_level: u32,
    pub mastery_points: u64,
    pub last_played: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchSummary {
    pub champion: String,
    pub win: bool,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub queue: String,
    pub duration_seconds: u64,
    pub played_at: Option<DateTime<Utc>>,
}

pub fn open_client() -> Result<LcuClient> {
    let path = league_lockfile().ok_or(Error::Lcu("lockfile do League não encontrado"))?;
    let lock = Lockfile::read(&path)?;
    if !lock.is_alive() {
        return Err(Error::StaleLockfile);
    }
    LcuClient::new(&lock)
}

/// O painel precisa responder mesmo quando um endpoint secundário da LCU
/// está lento. O summoner é a única leitura "crítica"; as demais são
/// opcionais, correm em paralelo e têm prazo curto.
const OVERVIEW_BUDGET: Duration = Duration::from_millis(2500);

pub fn overview() -> Result<LiveOverview> {
    overview_with_budget(OVERVIEW_BUDGET)
}

pub fn overview_with_budget(budget: Duration) -> Result<LiveOverview> {
    let client = open_client()?;
    overview_from_client(&client, budget)
}

pub fn overview_from_client(client: &LcuClient, budget: Duration) -> Result<LiveOverview> {
    let started = Instant::now();
    let mut degraded = Vec::new();

    let remaining = budget.saturating_sub(started.elapsed());
    let critical_timeout = remaining.min(Duration::from_millis(1800)).max(Duration::from_millis(250));
    let summoner = match client
        .get_optional_with_timeout::<Value>("/lol-summoner/v1/current-summoner", critical_timeout)
    {
        Ok(Some(value)) => parse_summoner(&value),
        // 404 = cliente aberto, ainda sem invocador logado. É um estado
        // legítimo, não uma falha de conexão.
        Ok(None) => None,
        Err(error) => {
            if matches!(error, Error::LcuTimeout) {
                degraded.push("summoner".to_owned());
            }
            None
        }
    };

    let remaining = budget.saturating_sub(started.elapsed()).max(Duration::from_millis(250));
    let optional: [(&'static str, &'static str); 4] = [
        ("phase", "/lol-gameflow/v1/gameflow-phase"),
        ("ranked", "/lol-ranked/v1/current-ranked-stats"),
        ("lobby", "/lol-lobby/v2/lobby"),
        ("champ_select", "/lol-champ-select/v1/session"),
    ];
    let (values, mut failures) = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(optional.len());
        for (name, path) in optional {
            let client = &client;
            let timeout = remaining.min(Duration::from_secs(2));
            handles.push((
                name,
                scope.spawn(move || client.get_optional_with_timeout::<Value>(path, timeout)),
            ));
        }
        let mut values = HashMap::new();
        let mut failures = Vec::new();
        for (name, handle) in handles {
            match handle.join() {
                Ok(Ok(Some(value))) => {
                    values.insert(name, value);
                }
                // 404 é ausência normal (sem lobby, sem champ select).
                Ok(Ok(None)) => {}
                _ => failures.push(name.to_owned()),
            }
        }
        (values, failures)
    });
    degraded.append(&mut failures);

    let phase = values
        .get("phase")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| "Desconhecido".to_owned());
    let (solo, flex) = values
        .get("ranked")
        .map(parse_ranks)
        .unwrap_or((None, None));
    let lobby = values.get("lobby").and_then(parse_lobby);
    let champ_select = values.get("champ_select").map(|value| {
        let names = champion_names_cached(&client);
        parse_champ_select(value, &names)
    });

    Ok(LiveOverview {
        connected: true,
        phase,
        summoner,
        solo,
        flex,
        lobby,
        champ_select,
        degraded,
        updated_at: Utc::now(),
    })
}

pub fn champions() -> Result<Vec<ChampionSummary>> {
    let client = open_client()?;
    let owned: Value = client.get("/lol-champions/v1/owned-champions-minimal")?;
    let Some(owned) = owned.as_array() else {
        return Err(Error::Lcu("lista de campeões indisponível"));
    };
    let mut mastery: HashMap<i64, (u32, u64, Option<DateTime<Utc>>)> = HashMap::new();
    if let Ok(entries) =
        client.get::<Value>("/lol-champion-mastery/v1/local-player/champion-mastery")
    {
        if let Some(entries) = entries.as_array() {
            for entry in entries {
                let Some(id) = entry.get("championId").and_then(Value::as_i64) else {
                    continue;
                };
                let level = entry
                    .get("championLevel")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as u32;
                let points = entry
                    .get("championPoints")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let last = entry
                    .get("lastPlayTime")
                    .and_then(Value::as_i64)
                    .and_then(millis);
                mastery.insert(id, (level, points, last));
            }
        }
    }
    let mut result = Vec::new();
    for champion in owned {
        let Some(id) = champion.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let (level, points, last) = mastery.get(&id).copied().unwrap_or((0, 0, None));
        result.push(ChampionSummary {
            id,
            name: champion
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Campeão")
                .to_owned(),
            title: champion
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            mastery_level: level,
            mastery_points: points,
            last_played: last,
        });
    }
    if result.is_empty() {
        return Err(Error::Lcu("lista de campeões indisponível"));
    }
    result.sort_by(|a, b| {
        b.mastery_points
            .cmp(&a.mastery_points)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(result)
}

pub fn matches(limit: usize) -> Result<Vec<MatchSummary>> {
    let client = open_client()?;
    let limit = limit.clamp(1, 20);
    let Some(summoner) =
        client.get_optional_with_timeout::<Value>("/lol-summoner/v1/current-summoner", Duration::from_secs(2))?
    else {
        return Ok(Vec::new());
    };
    let summoner_id = summoner.get("summonerId").and_then(value_i64);
    let names = champion_names_cached(&client);
    let path = format!(
        "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex={limit}"
    );
    let Some(history) =
        client.get_optional_with_timeout::<Value>(&path, Duration::from_secs(4))?
    else {
        return Ok(Vec::new());
    };
    let games = history
        .pointer("/games/games")
        .and_then(Value::as_array)
        .or_else(|| history.get("games").and_then(Value::as_array));
    let Some(games) = games else {
        return Ok(Vec::new());
    };
    Ok(games
        .iter()
        .filter_map(|game| parse_match(game, summoner_id, &names))
        .collect())
}

pub fn accept_ready_check() -> Result<()> {
    let client = open_client()?;
    let (status, _) =
        client.request_value(Method::POST, "/lol-matchmaking/v1/ready-check/accept", None)?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("aceitar partida: HTTP {status}")))
    }
}

pub fn set_status(message: &str) -> Result<()> {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > 100 {
        return Err(Error::Invalid("status deve ter entre 1 e 100 caracteres"));
    }
    if message.chars().any(char::is_control) {
        return Err(Error::Invalid("status contém caracteres inválidos"));
    }
    let client = open_client()?;
    let (status, _) = client.request_value(
        Method::PUT,
        "/lol-chat/v1/me",
        Some(&json!({ "statusMessage": message })),
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("status: HTTP {status}")))
    }
}

pub fn set_icon(icon_id: u64) -> Result<()> {
    if icon_id == 0 || icon_id > 10_000 {
        return Err(Error::Invalid("ícone fora do intervalo"));
    }
    let client = open_client()?;
    let (status, _) = client.request_value(
        Method::PUT,
        "/lol-summoner/v1/current-summoner/icon",
        Some(&json!({ "profileIconId": icon_id })),
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("ícone: HTTP {status}")))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileVisual {
    pub profile_icon_id: u64,
    pub profile_icon_data: String,
    pub background_skin_id: u64,
    pub background_skin_name: String,
    pub background_champion: String,
    pub background_splash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileIconChoice {
    pub id: u64,
    pub data: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileIcons {
    pub current: u64,
    pub complete: bool,
    pub icons: Vec<ProfileIconChoice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileBanner {
    pub id: String,
    pub name: String,
    pub owned: bool,
    pub asset_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileBanners {
    pub current_banner: String,
    pub current_crest: String,
    pub selected_prestige_crest: u64,
    pub banners: Vec<ProfileBanner>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChampionVisual {
    pub id: u64,
    pub name: String,
    pub title: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkinVisual {
    pub id: u64,
    pub name: String,
    pub owned: bool,
    pub is_base: bool,
    pub tile: String,
    pub splash_path: String,
}

pub fn profile_visual() -> Result<ProfileVisual> {
    let client = open_client()?;
    let summoner: Value = client.get("/lol-summoner/v1/current-summoner")?;
    let profile_icon_id = summoner
        .get("profileIconId")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let profile: Value = client.get("/lol-summoner/v1/current-summoner/summoner-profile")?;
    let background_skin_id = profile
        .get("backgroundSkinId")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let profile_icon_data = profile_icon_data(&client, profile_icon_id);
    if background_skin_id == 0 {
        return Ok(ProfileVisual {
            profile_icon_id,
            profile_icon_data,
            background_skin_id: 0,
            background_skin_name: String::new(),
            background_champion: String::new(),
            background_splash: String::new(),
        });
    }
    let champion_id = background_skin_id / 1000;
    let champions = champion_names(&client);
    let mut skin_name = String::new();
    let mut splash_path = String::new();
    if let Ok(skins) = client.get::<Value>(&format!(
        "/lol-champions/v1/inventories/{}/champions/{champion_id}/skins",
        summoner
            .get("summonerId")
            .and_then(value_i64)
            .unwrap_or_default()
    )) {
        if let Some(skins) = skins.as_array() {
            if let Some(skin) = skins
                .iter()
                .find(|skin| skin.get("id").and_then(Value::as_u64) == Some(background_skin_id))
            {
                skin_name = skin
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                splash_path = skin
                    .get("splashPath")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
            }
        }
    }
    let background_champion =
        champion_name_by_id(&champions, champion_id).unwrap_or_else(|| "Campeão".to_owned());
    let background_splash = fetch_asset_data_url(&client, &splash_path).unwrap_or_default();
    Ok(ProfileVisual {
        profile_icon_id,
        profile_icon_data,
        background_skin_id,
        background_skin_name: skin_name,
        background_champion,
        background_splash,
    })
}

pub fn profile_icons() -> Result<ProfileIcons> {
    let client = open_client()?;
    let summoner: Value = client.get("/lol-summoner/v1/current-summoner")?;
    let current = summoner
        .get("profileIconId")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let inventory = client.get::<Value>("/lol-inventory/v2/inventory/SUMMONER_ICON");
    let mut ids = Vec::new();
    let mut complete = true;
    match inventory {
        Ok(value) => {
            if let Some(items) = value.as_array() {
                for item in items {
                    if item.get("owned").and_then(Value::as_bool) == Some(false) {
                        continue;
                    }
                    if let Some(id) = item.get("itemId").and_then(Value::as_u64) {
                        if id > 0 && !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
            }
        }
        Err(_) => complete = false,
    }
    if current > 0 && !ids.contains(&current) {
        ids.push(current);
    }
    ids.sort_unstable();
    let icons = ids
        .into_iter()
        .filter_map(|id| {
            let data = profile_icon_data(&client, id);
            if data.is_empty() {
                None
            } else {
                Some(ProfileIconChoice { id, data })
            }
        })
        .collect();
    Ok(ProfileIcons {
        current,
        complete,
        icons,
    })
}

pub fn champion_visuals() -> Result<Vec<ChampionVisual>> {
    let client = open_client()?;
    let owned: Value = client.get("/lol-champions/v1/owned-champions-minimal")?;
    let Some(owned) = owned.as_array() else {
        return Err(Error::Lcu("lista de campeões indisponível"));
    };
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for champion in owned {
        let Some(id) = champion.get("id").and_then(Value::as_u64) else {
            continue;
        };
        // Some LCU builds include legacy 6xxxx variants of the same champion
        // (e.g. 60266 for Aatrox alongside 266). Real champion ids are < 60000.
        if id >= 60_000 || !seen.insert(id) {
            continue;
        }
        let path = champion
            .get("squarePortraitPath")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("/lol-game-data/assets/v1/champion-icons/{id}.png"));
        result.push(ChampionVisual {
            id,
            name: champion
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Campeão")
                .to_owned(),
            title: champion
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            icon: fetch_asset_data_url(&client, &path).unwrap_or_default(),
        });
    }
    if result.is_empty() {
        return Err(Error::Lcu("lista de campeões indisponível"));
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

pub fn champion_skins(champion_id: u64) -> Result<Vec<SkinVisual>> {
    if champion_id == 0 || champion_id > 10_000 {
        return Err(Error::Invalid("campeão fora do intervalo"));
    }
    let client = open_client()?;
    let summoner: Value = client.get("/lol-summoner/v1/current-summoner")?;
    let summoner_id = summoner
        .get("summonerId")
        .and_then(value_i64)
        .unwrap_or_default();
    let skins: Value = client.get(&format!(
        "/lol-champions/v1/inventories/{summoner_id}/champions/{champion_id}/skins"
    ))?;
    let Some(skins) = skins.as_array() else {
        return Err(Error::Lcu("skins do campeão indisponíveis"));
    };
    let mut result = Vec::new();
    for skin in skins {
        let Some(id) = skin.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let tile_path = skin
            .get("tilePath")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let splash_path = skin
            .get("splashPath")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let owned = skin
            .pointer("/ownership/owned")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        result.push(SkinVisual {
            id,
            name: skin
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Skin")
                .to_owned(),
            owned,
            is_base: skin.get("isBase").and_then(Value::as_bool).unwrap_or(false),
            tile: fetch_asset_data_url(&client, &tile_path).unwrap_or_default(),
            splash_path,
        });
    }
    result.sort_by(|a, b| {
        b.owned
            .cmp(&a.owned)
            .then_with(|| b.is_base.cmp(&a.is_base))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(result)
}

pub fn set_background(skin_id: u64) -> Result<()> {
    if skin_id == 0 || skin_id > 100_000_000 {
        return Err(Error::Invalid("skin fora do intervalo"));
    }
    let client = open_client()?;
    let (status, _) = client.request_value(
        Method::POST,
        "/lol-summoner/v1/current-summoner/summoner-profile",
        Some(&json!({ "key": "backgroundSkinId", "value": skin_id })),
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("banner: HTTP {status}")))
    }
}

pub fn profile_banners() -> Result<ProfileBanners> {
    let client = open_client()?;
    let current: Value = client.get("/lol-regalia/v2/current-summoner/regalia")?;
    let current_banner = current
        .get("bannerType")
        .map(value_to_text)
        .unwrap_or_else(|| "blank".to_owned());
    let current_crest = current
        .get("crestType")
        .map(value_to_text)
        .unwrap_or_else(|| "blank".to_owned());
    let selected_prestige_crest = current
        .get("selectedPrestigeCrest")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let inventory: Value = client.get("/lol-regalia/v3/inventory/REGALIA_BANNER")?;
    let Some(entries) = inventory.as_object() else {
        return Err(Error::Lcu("catálogo de banners indisponível"));
    };
    let mut banners = Vec::new();
    for (id, entry) in entries {
        let item = entry
            .get("items")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .unwrap_or(entry);
        let asset_path = item
            .get("assetPath")
            .or_else(|| entry.get("assetPath"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if !valid_asset_path(&asset_path) {
            continue;
        }
        let name = item
            .get("localizedName")
            .or_else(|| entry.get("localizedName"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Banner {id}"));
        let owned = entry
            .get("isOwned")
            .or_else(|| item.get("isOwned"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        banners.push(ProfileBanner {
            id: id.clone(),
            name,
            owned,
            asset_path,
        });
    }
    banners.sort_by(|a, b| {
        a.id.parse::<u64>()
            .unwrap_or(u64::MAX)
            .cmp(&b.id.parse::<u64>().unwrap_or(u64::MAX))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(ProfileBanners {
        current_banner,
        current_crest,
        selected_prestige_crest,
        banners,
    })
}

pub fn set_regalia_banner(banner_type: String) -> Result<()> {
    let banner_type = banner_type.trim();
    if banner_type.is_empty()
        || banner_type.len() > 32
        || !banner_type
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(Error::Invalid("banner inválido"));
    }
    let client = open_client()?;
    let current: Value = client.get("/lol-regalia/v2/current-summoner/regalia")?;
    let crest_type = current
        .get("crestType")
        .cloned()
        .unwrap_or_else(|| json!("blank"));
    let selected_prestige_crest = current
        .get("selectedPrestigeCrest")
        .cloned()
        .unwrap_or_else(|| json!(0));
    let body = json!({
        "bannerType": banner_type,
        "crestType": crest_type,
        "selectedPrestigeCrest": selected_prestige_crest,
    });
    let (status, _) = client.request_value(
        Method::PUT,
        "/lol-regalia/v2/current-summoner/regalia",
        Some(&body),
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("banner: HTTP {status}")))
    }
}

fn value_to_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        _ => String::new(),
    }
}

pub fn asset_data_url(path: &str) -> Result<String> {
    if !valid_asset_path(path) {
        return Err(Error::Invalid("caminho de asset inválido"));
    }
    let client = open_client()?;
    fetch_asset_data_url(&client, path).ok_or(Error::Lcu("imagem indisponível na LCU"))
}

fn profile_icon_data(client: &LcuClient, id: u64) -> String {
    if id == 0 {
        return String::new();
    }
    fetch_asset_data_url(
        client,
        &format!("/lol-game-data/assets/v1/profile-icons/{id}.jpg"),
    )
    .unwrap_or_default()
}

fn champion_name_by_id(names: &HashMap<i64, String>, id: u64) -> Option<String> {
    names.get(&(id as i64)).cloned()
}

fn fetch_asset_data_url(client: &LcuClient, path: &str) -> Option<String> {
    if !valid_asset_path(path) {
        return None;
    }
    let bytes = client.get_bytes(path).ok()?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mime = asset_mime(path)?;
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    Some(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

fn valid_asset_path(path: &str) -> bool {
    path.starts_with("/lol-game-data/assets/")
        && path.len() <= 512
        && !path.contains("..")
        && !path.contains('\\')
        && !path.contains('?')
        && !path.contains('#')
        && asset_mime(path).is_some()
}

fn asset_mime(path: &str) -> Option<&'static str> {
    if path.ends_with(".png") {
        Some("image/png")
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        Some("image/jpeg")
    } else if path.ends_with(".webp") {
        Some("image/webp")
    } else {
        None
    }
}

fn parse_summoner(value: &Value) -> Option<SummonerSummary> {
    let game_name = value.get("gameName").and_then(Value::as_str).unwrap_or("");
    let tag = value.get("tagLine").and_then(Value::as_str).unwrap_or("");
    let display = value
        .get("displayName")
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = if !game_name.is_empty() && !tag.is_empty() {
        format!("{game_name}#{tag}")
    } else if !display.is_empty() {
        display.to_owned()
    } else {
        "Invocador".to_owned()
    };
    Some(SummonerSummary {
        name,
        level: value
            .get("summonerLevel")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        icon_id: value
            .get("profileIconId")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    })
}

fn parse_ranks(value: &Value) -> (Option<Rank>, Option<Rank>) {
    let Some(map) = value.get("queueMap") else {
        return (None, None);
    };
    (
        map.get("RANKED_SOLO_5x5")
            .and_then(|raw| parse_rank("RANKED_SOLO_5x5", raw)),
        map.get("RANKED_FLEX_SR")
            .and_then(|raw| parse_rank("RANKED_FLEX_SR", raw)),
    )
}

fn parse_rank(queue: &str, raw: &Value) -> Option<Rank> {
    let tier = raw.get("tier").and_then(Value::as_str)?.to_owned();
    if tier.is_empty() || tier == "NA" {
        return None;
    }
    Some(Rank {
        queue: queue.to_owned(),
        tier,
        division: raw
            .get("division")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        lp: raw.get("leaguePoints").and_then(Value::as_u64).unwrap_or(0) as u32,
        wins: raw.get("wins").and_then(Value::as_u64).unwrap_or(0) as u32,
        losses: raw.get("losses").and_then(Value::as_u64).unwrap_or(0) as u32,
        provisional: raw
            .get("provisional")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_lobby(value: &Value) -> Option<LobbySummary> {
    let queue_id = value
        .get("gameConfig")
        .and_then(|config| config.get("queueId"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(LobbySummary {
        queue: queue_label(queue_id as u32),
        members: value
            .get("members")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0),
    })
}

fn parse_champ_select(value: &Value, names: &HashMap<i64, String>) -> ChampSelectSummary {
    let local_cell = value.get("localPlayerCellId").and_then(Value::as_i64);
    let my_champion = local_cell.and_then(|cell| {
        value
            .get("myTeam")
            .and_then(Value::as_array)
            .and_then(|team| {
                team.iter()
                    .find(|member| member.get("cellId").and_then(Value::as_i64) == Some(cell))
            })
            .and_then(|member| member.get("championId").and_then(Value::as_i64))
            .filter(|id| *id > 0)
            .map(|id| champion_name(names, id))
    });
    let mut my_pick = None;
    let mut my_ban = None;
    let mut my_turn = false;
    if let (Some(cell), Some(actions)) =
        (local_cell, value.get("actions").and_then(Value::as_array))
    {
        for group in actions {
            let Some(group) = group.as_array() else {
                continue;
            };
            for action in group {
                if action.get("actorCellId").and_then(Value::as_i64) != Some(cell) {
                    continue;
                }
                if action
                    .get("isInProgress")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    my_turn = true;
                }
                let id = action
                    .get("championId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if id <= 0 {
                    continue;
                }
                let name = champion_name(names, id);
                match action.get("type").and_then(Value::as_str).unwrap_or("") {
                    "ban" => my_ban = Some(name),
                    "pick" => my_pick = Some(name),
                    _ => {}
                }
            }
        }
    }
    ChampSelectSummary {
        active: true,
        my_champion,
        my_pick,
        my_ban,
        my_turn,
    }
}

fn parse_match(
    game: &Value,
    summoner_id: Option<i64>,
    names: &HashMap<i64, String>,
) -> Option<MatchSummary> {
    let participants = game.get("participants").and_then(Value::as_array)?;
    let participant_id = summoner_id.and_then(|target| {
        game.get("participantIdentities")
            .and_then(Value::as_array)
            .and_then(|identities| {
                identities.iter().find_map(|identity| {
                    let player = identity.get("player")?;
                    if player.get("summonerId").and_then(value_i64) == Some(target) {
                        identity.get("participantId").and_then(Value::as_i64)
                    } else {
                        None
                    }
                })
            })
    });
    let participant = participant_id
        .and_then(|id| {
            participants
                .iter()
                .find(|p| p.get("participantId").and_then(Value::as_i64) == Some(id))
        })
        .or_else(|| participants.first())?;
    let champion_id = participant
        .get("championId")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let stats = participant.get("stats")?;
    Some(MatchSummary {
        champion: champion_name(names, champion_id),
        win: stats.get("win").and_then(Value::as_bool).unwrap_or(false),
        kills: stats.get("kills").and_then(Value::as_u64).unwrap_or(0) as u32,
        deaths: stats.get("deaths").and_then(Value::as_u64).unwrap_or(0) as u32,
        assists: stats.get("assists").and_then(Value::as_u64).unwrap_or(0) as u32,
        queue: queue_label(game.get("queueId").and_then(Value::as_u64).unwrap_or(0) as u32),
        duration_seconds: game
            .get("gameDuration")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        played_at: game
            .get("gameCreation")
            .and_then(Value::as_i64)
            .and_then(millis),
    })
}

fn champion_names(client: &LcuClient) -> HashMap<i64, String> {
    champion_names_with_timeout(client, Duration::from_secs(2))
}

fn champion_names_with_timeout(client: &LcuClient, timeout: Duration) -> HashMap<i64, String> {
    let mut map = HashMap::new();
    if let Ok(owned) = client.get_with_timeout::<Value>(
        "/lol-champions/v1/owned-champions-minimal",
        timeout,
    ) {
        if let Some(owned) = owned.as_array() {
            for champion in owned {
                if let (Some(id), Some(name)) = (
                    champion.get("id").and_then(Value::as_i64),
                    champion.get("name").and_then(Value::as_str),
                ) {
                    map.insert(id, name.to_owned());
                }
            }
        }
    }
    map
}

/// O catálogo de campeões muda raramente; repetir a leitura a cada refresh
/// adiciona latência sem ganho. Cache curto, em memória, sem dado sensível.
fn champion_names_cached(client: &LcuClient) -> HashMap<i64, String> {
    static CACHE: OnceLock<Mutex<Option<(Instant, HashMap<i64, String>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((loaded_at, names)) = guard.as_ref() {
            if loaded_at.elapsed() < Duration::from_secs(600) {
                return names.clone();
            }
        }
    }
    let names = champion_names(client);
    if !names.is_empty() {
        let mut guard = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some((Instant::now(), names.clone()));
    }
    names
}

fn champion_name(names: &HashMap<i64, String>, id: i64) -> String {
    names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Campeão {id}"))
}

fn value_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn millis(value: i64) -> Option<DateTime<Utc>> {
    DateTime::<Utc>::from_timestamp_millis(value)
}

fn queue_label(queue_id: u32) -> String {
    match queue_id {
        420 => "Ranqueada Solo".to_owned(),
        440 => "Ranqueada Flex".to_owned(),
        450 => "ARAM".to_owned(),
        400 => "Normal".to_owned(),
        430 => "Normal".to_owned(),
        490 => "Quickplay".to_owned(),
        900 => "URF".to_owned(),
        1020 => "Um por Todos".to_owned(),
        1700 => "Arena".to_owned(),
        0 => "Custom".to_owned(),
        other => format!("Fila {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use httpmock::prelude::*;
    use serde_json::json;

    fn mock_summoner(server: &MockServer, status: u16) {
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-summoner/v1/current-summoner");
            then.status(status).json_body(json!({
                "gameName": "Teste",
                "tagLine": "BR1",
                "displayName": "Teste",
                "summonerLevel": 10,
                "profileIconId": 1
            }));
        });
    }

    #[test]
    fn overview_returns_partial_instead_of_waiting_for_slow_endpoint() {
        let server = MockServer::start();
        mock_summoner(&server, 200);
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-gameflow/v1/gameflow-phase");
            then.status(200).json_body(json!("Lobby"));
        });
        let _ = server.mock(|when, then| {
            when.method(GET)
                .path("/lol-ranked/v1/current-ranked-stats");
            then.status(200)
                .delay(Duration::from_millis(1500))
                .json_body(json!({"queueMap": {}}));
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-lobby/v2/lobby");
            then.status(404);
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(404);
        });

        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let started = Instant::now();
        let overview =
            overview_from_client(&client, Duration::from_millis(400)).unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(1200),
            "overview excedeu o orçamento: {:?}",
            started.elapsed()
        );
        assert!(overview.connected);
        assert!(overview.degraded.contains(&"ranked".to_owned()));
        assert_eq!(overview.summoner.as_ref().map(|s| s.name.as_str()), Some("Teste#BR1"));
    }

    fn fixture(name: &str) -> Value {
        let text = match name {
            "summoner" => include_str!("../../tests/fixtures/lcu/summoner.json"),
            "ranked" => include_str!("../../tests/fixtures/lcu/ranked.json"),
            "owned-champions" => include_str!("../../tests/fixtures/lcu/owned-champions.json"),
            "match-history" => include_str!("../../tests/fixtures/lcu/match-history.json"),
            other => panic!("fixture desconhecida: {other}"),
        };
        serde_json::from_str(text).expect("fixture JSON válido")
    }

    fn fixture_names() -> HashMap<i64, String> {
        let owned = fixture("owned-champions");
        let mut names = HashMap::new();
        for champion in owned.as_array().expect("lista") {
            if let (Some(id), Some(name)) = (
                champion.get("id").and_then(Value::as_i64),
                champion.get("name").and_then(Value::as_str),
            ) {
                names.insert(id, name.to_owned());
            }
        }
        names
    }

    #[test]
    fn contract_summoner_fixture_parses() {
        let summoner = parse_summoner(&fixture("summoner")).unwrap();
        assert_eq!(summoner.name, "Teste#BR1");
        assert!(summoner.level > 0);
        assert!(summoner.icon_id > 0);
    }

    #[test]
    fn contract_ranked_fixture_prefers_exact_queues() {
        let (solo, flex) = parse_ranks(&fixture("ranked"));
        let solo = solo.expect("solo no fixture");
        let flex = flex.expect("flex no fixture");
        assert_eq!(solo.queue, "RANKED_SOLO_5x5");
        assert_eq!(solo.tier, "MASTER");
        assert_eq!(flex.queue, "RANKED_FLEX_SR");
    }

    #[test]
    fn contract_match_fixture_parses_a_real_game() {
        let history = fixture("match-history");
        let game = history
            .pointer("/games/games/0")
            .expect("primeiro jogo do fixture");
        let names = fixture_names();
        let matched = parse_match(game, Some(0), &names).expect("partida");
        assert!(!matched.champion.is_empty());
        assert!(matched.duration_seconds > 0);
        assert!(matched.kills + matched.deaths + matched.assists > 0);
    }

    #[test]
    fn champ_select_prefers_local_player_pick_and_ban() {
        let value = json!({
            "localPlayerCellId": 2,
            "myTeam": [{"cellId": 2, "championId": 64}],
            "actions": [
                [{"actorCellId": 2, "type": "ban", "championId": 1}],
                [{"actorCellId": 2, "type": "pick", "championId": 64, "isInProgress": true}]
            ]
        });
        let names = HashMap::from([(1, "Annie".to_owned()), (64, "Lee Sin".to_owned())]);
        let select = parse_champ_select(&value, &names);
        assert_eq!(select.my_champion.as_deref(), Some("Lee Sin"));
        assert_eq!(select.my_pick.as_deref(), Some("Lee Sin"));
        assert_eq!(select.my_ban.as_deref(), Some("Annie"));
        assert!(select.my_turn);
    }

    #[test]
    fn logged_out_client_is_connected_not_an_error() {
        let server = MockServer::start();
        mock_summoner(&server, 404);
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-gameflow/v1/gameflow-phase");
            then.status(200).json_body(json!("Lobby"));
        });
        let _ = server.mock(|when, then| {
            when.method(GET)
                .path("/lol-ranked/v1/current-ranked-stats");
            then.status(404);
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-lobby/v2/lobby");
            then.status(404);
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(404);
        });

        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let overview =
            overview_from_client(&client, Duration::from_millis(800)).unwrap();
        assert!(overview.connected);
        assert!(overview.summoner.is_none());
        assert_eq!(overview.phase, "Lobby");
        assert!(overview.degraded.is_empty(), "{:?}", overview.degraded);
    }
}
