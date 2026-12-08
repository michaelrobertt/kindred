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
pub struct ChampSelectState {
    pub active: bool,
    pub phase: String,
    pub game_id: i64,
    pub local_cell_id: i64,
    pub my_role: String,
    pub my_champion_id: i64,
    pub my_champion: String,
    pub my_pick_action_id: i64,
    pub my_ban_action_id: i64,
    pub my_pick: String,
    pub my_ban: String,
    pub my_turn: bool,
    pub pickable_ids: Vec<i64>,
    pub banned_ids: Vec<i64>,
    pub ally_hover_ids: Vec<i64>,
    pub enemy_hover_ids: Vec<i64>,
    pub timer_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FriendSummary {
    pub id: String,
    pub name: String,
    pub game_name: String,
    pub tag_line: String,
    pub availability: String,
    pub icon: u64,
    pub note: String,
    pub is_online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChallengeToken {
    pub id: u64,
    pub name: String,
    pub level: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChallengeTokens {
    /// Sempre 3 posições; 0 significa slot vazio. Duplicatas são permitidas.
    pub slots: Vec<u64>,
    pub tokens: Vec<ChallengeToken>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChallengeTitle {
    pub id: String,
    pub name: String,
    /// common | rare | epic | legendary
    pub rarity: String,
    pub owned: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChallengeTitles {
    pub selected: String,
    pub titles: Vec<ChallengeTitle>,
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
    pub champion_id: u64,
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
    let critical_timeout = remaining
        .min(Duration::from_millis(1800))
        .max(Duration::from_millis(250));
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

    let remaining = budget
        .saturating_sub(started.elapsed())
        .max(Duration::from_millis(250));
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
        let names = champion_names_cached(client);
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
    let Some(summoner) = client.get_optional_with_timeout::<Value>(
        "/lol-summoner/v1/current-summoner",
        Duration::from_secs(2),
    )?
    else {
        return Ok(Vec::new());
    };
    let summoner_id = summoner.get("summonerId").and_then(value_i64);
    let names = champion_names_cached(&client);
    let path = format!(
        "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex={limit}"
    );
    let Some(history) = client.get_optional_with_timeout::<Value>(&path, Duration::from_secs(4))?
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

const CHAMP_SELECT_ROLES: [&str; 5] = ["top", "jungle", "middle", "bottom", "utility"];
const CHALLENGE_LEVELS: [&str; 11] = [
    "IRON",
    "BRONZE",
    "SILVER",
    "GOLD",
    "PLATINUM",
    "EMERALD",
    "DIAMOND",
    "MASTER",
    "GRANDMASTER",
    "CHALLENGER",
    "NONE",
];
const PRESENCE_VALUES: [&str; 5] = ["online", "away", "offline", "mobile", "dnd"];
const REMOVE_ALL_DELAY: Duration = Duration::from_millis(120);
const MAX_FRIEND_REMOVALS: usize = 1000;
const CHALLENGES_CATALOG_PATH: &str = "/lol-challenges/v1/challenges/local-player";
const CHALLENGES_SUMMARY_PATH: &str = "/lol-challenges/v1/summary-player-data/local-player";
const CHALLENGES_UPDATE_PATH: &str = "/lol-challenges/v1/update-player-preferences";
const TITLES_ALL_PATH: &str = "/lol-challenges/v2/titles/all";
const TITLES_LOCAL_PATH: &str = "/lol-challenges/v2/titles/local-player";

impl ChampSelectState {
    fn idle() -> Self {
        Self {
            active: false,
            phase: "Idle".to_owned(),
            game_id: 0,
            local_cell_id: -1,
            my_role: String::new(),
            my_champion_id: 0,
            my_champion: String::new(),
            my_pick_action_id: 0,
            my_ban_action_id: 0,
            my_pick: String::new(),
            my_ban: String::new(),
            my_turn: false,
            pickable_ids: Vec::new(),
            banned_ids: Vec::new(),
            ally_hover_ids: Vec::new(),
            enemy_hover_ids: Vec::new(),
            timer_ms: 0,
        }
    }
}

pub fn champ_select_state() -> Result<ChampSelectState> {
    let client = open_client()?;
    champ_select_state_from_client(&client)
}

fn champ_select_state_from_client(client: &LcuClient) -> Result<ChampSelectState> {
    let Some(session) = client.get_optional_with_timeout::<Value>(
        "/lol-champ-select/v1/session",
        Duration::from_secs(2),
    )?
    else {
        // 404 = fora do champ select. É um estado legítimo, não um erro.
        return Ok(ChampSelectState::idle());
    };
    let names = champion_names_cached(client);
    let pickable = owned_champion_ids(client);
    Ok(parse_champ_select_state(&session, &names, &pickable))
}

pub fn champ_select_action(action_id: i64, champion_id: i64, complete: bool) -> Result<()> {
    let client = open_client()?;
    champ_select_action_from_client(&client, action_id, champion_id, complete)
}

fn champ_select_action_from_client(
    client: &LcuClient,
    action_id: i64,
    champion_id: i64,
    complete: bool,
) -> Result<()> {
    if action_id <= 0 {
        return Err(Error::Invalid("ação inválida"));
    }
    if champion_id <= 0 || champion_id > 60_000 {
        return Err(Error::Invalid("campeão inválido"));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    let local_cell = loop {
        let Some(session) = client.get_optional_with_timeout::<Value>(
            "/lol-champ-select/v1/session",
            Duration::from_secs(2),
        )?
        else {
            return Err(Error::Lcu("champ select não está ativo"));
        };
        let local_cell = session
            .get("localPlayerCellId")
            .and_then(value_i64)
            .unwrap_or(-1);
        if local_cell < 0 {
            return Err(Error::Lcu("jogador local fora do champ select"));
        }
        let Some(action) = find_action(&session, action_id) else {
            return Err(Error::Lcu("ação não encontrada no champ select"));
        };
        // Nunca confirmar a ação de outro jogador: a LCU aceitaria o POST.
        if action.get("actorCellId").and_then(value_i64) != Some(local_cell) {
            return Err(Error::Lcu("ação pertence a outro jogador"));
        }
        let kind = action.get("type").and_then(Value::as_str).unwrap_or("");
        if kind != "pick" && kind != "ban" {
            return Err(Error::Lcu("ação não é pick nem ban"));
        }
        if action
            .get("completed")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            // Confirmar de novo uma ação já concluída é idempotente. Se o
            // campeão for outro, a ação mudou e não podemos fingir sucesso.
            if complete {
                let chosen = action.get("championId").and_then(value_i64).unwrap_or(0);
                if chosen > 0 && chosen != champion_id {
                    return Err(Error::Lcu("ação já concluída com outro campeão"));
                }
                return Ok(());
            }
            return Err(Error::Lcu("ação já concluída"));
        }
        let in_progress = action
            .get("isInProgress")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        // Preparar o hover cedo é seguro, mas a LCU recusa o POST de
        // confirmação antes de a ação virar a vez do jogador. Esperar aqui
        // evita o sintoma "só seleciona e nunca confirma".
        if !complete || in_progress {
            break local_cell;
        }
        if Instant::now() >= deadline {
            return Err(Error::Lcu("aguardando sua vez no champ select"));
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let _ = local_cell;
    let (status, _) = client.request_value(
        Method::PATCH,
        &format!("/lol-champ-select/v1/session/actions/{action_id}"),
        Some(&json!({ "championId": champion_id })),
    )?;
    if !status.is_success() {
        return Err(Error::LcuHttp(format!("selecionar campeão: HTTP {status}")));
    }
    if !complete {
        return Ok(());
    }
    // Dá à LCU um instante para propagar o campeão antes de concluir. Em
    // seguida tenta o POST e confirma pelo estado real da sessão; alguns
    // clientes devolvem erro no POST mesmo tendo concluído a ação.
    std::thread::sleep(Duration::from_millis(120));
    let mut last_status = None;
    for attempt in 0..3 {
        let (status, _) = client.request_value(
            Method::POST,
            &format!("/lol-champ-select/v1/session/actions/{action_id}/complete"),
            None,
        )?;
        last_status = Some(status);
        if status.is_success() {
            break;
        }
        if attempt < 2 {
            std::thread::sleep(Duration::from_millis(220));
        }
    }
    // A sessão pode demorar alguns milissegundos para refletir o POST. Não
    // declare falha só porque a primeira leitura veio antes da propagação.
    for attempt in 0..6 {
        if action_completed(client, action_id) {
            return Ok(());
        }
        if attempt < 5 {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    match last_status {
        Some(status) => Err(Error::LcuHttp(format!("confirmar ação: HTTP {status}"))),
        None => Err(Error::Lcu("não foi possível confirmar a ação")),
    }
}

fn action_completed(client: &LcuClient, action_id: i64) -> bool {
    client
        .get_optional_with_timeout::<Value>("/lol-champ-select/v1/session", Duration::from_secs(2))
        .ok()
        .flatten()
        .and_then(|session| find_action(&session, action_id).cloned())
        .and_then(|action| action.get("completed").and_then(Value::as_bool))
        .unwrap_or(false)
}

pub fn dodge_champ_select() -> Result<()> {
    let client = open_client()?;
    let (status, _) = client.request_value(
        Method::POST,
        "/lol-champ-select/v1/session/my-selection/quit",
        None,
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!(
            "sair do champ select: HTTP {status}"
        )))
    }
}

pub fn restart_client_ux() -> Result<()> {
    let client = open_client()?;
    let (status, _) =
        client.request_value(Method::POST, "/riotclient/kill-and-restart-ux", None)?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("reiniciar cliente: HTTP {status}")))
    }
}

pub fn set_presence(availability: &str) -> Result<()> {
    let availability = availability.trim().to_ascii_lowercase();
    if !PRESENCE_VALUES.contains(&availability.as_str()) {
        return Err(Error::Invalid(
            "presença inválida: use online, away, offline, mobile ou dnd",
        ));
    }
    let client = open_client()?;
    let (status, _) = client.request_value(
        Method::PUT,
        "/lol-chat/v1/me",
        Some(&json!({ "availability": availability })),
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("presença: HTTP {status}")))
    }
}

pub fn friends() -> Result<Vec<FriendSummary>> {
    let client = open_client()?;
    friends_from_client(&client)
}

fn friends_from_client(client: &LcuClient) -> Result<Vec<FriendSummary>> {
    let value = client.get::<Value>("/lol-chat/v1/friends")?;
    let Some(list) = value.as_array() else {
        return Err(Error::Lcu("lista de amigos indisponível"));
    };
    Ok(parse_friends(list))
}

fn parse_friends(list: &[Value]) -> Vec<FriendSummary> {
    let mut result = Vec::new();
    for friend in list {
        let id = friend.get("id").map(value_to_text).unwrap_or_default();
        if id.trim().is_empty() {
            continue;
        }
        let availability = friend
            .get("availability")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let game_name = friend
            .get("gameName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let tag_line = friend
            .get("gameTag")
            .or_else(|| friend.get("tagLine"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let raw_name = friend.get("name").and_then(Value::as_str).unwrap_or("");
        let name = if !raw_name.trim().is_empty() {
            raw_name.trim().to_owned()
        } else if !game_name.is_empty() && !tag_line.is_empty() {
            format!("{game_name}#{tag_line}")
        } else if !game_name.is_empty() {
            game_name.clone()
        } else {
            "Amigo".to_owned()
        };
        result.push(FriendSummary {
            id,
            name,
            game_name,
            tag_line,
            availability: availability.clone(),
            icon: friend.get("icon").and_then(value_u64).unwrap_or(0),
            note: friend
                .get("note")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            is_online: !availability.is_empty() && availability != "offline",
        });
    }
    result.sort_by(|a, b| {
        b.is_online
            .cmp(&a.is_online)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    result
}

pub fn remove_friend(friend_id: &str) -> Result<()> {
    let friend_id = validate_friend_id(friend_id)?;
    let client = open_client()?;
    remove_friend_from_client(&client, friend_id)
}

fn validate_friend_id(friend_id: &str) -> Result<&str> {
    let value = friend_id.trim();
    if value.is_empty()
        || value.len() > 64
        || !value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(Error::Invalid("identificador de amigo inválido"));
    }
    Ok(value)
}

fn remove_friend_from_client(client: &LcuClient, friend_id: &str) -> Result<()> {
    let (status, _) = client.request_value(
        Method::DELETE,
        &format!("/lol-chat/v1/friends/{friend_id}"),
        None,
    )?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("remover amigo: HTTP {status}")))
    }
}

pub fn remove_all_friends() -> Result<u32> {
    let client = open_client()?;
    let list = friends_from_client(&client)?;
    let mut removed = 0u32;
    let mut failures = 0u32;
    for friend in list.iter().take(MAX_FRIEND_REMOVALS) {
        let outcome = match validate_friend_id(&friend.id) {
            Ok(id) => remove_friend_from_client(&client, id),
            Err(_) => Err(Error::Invalid("identificador de amigo inválido")),
        };
        match outcome {
            Ok(()) => {
                removed = removed.saturating_add(1);
                failures = 0;
            }
            Err(_) => {
                failures += 1;
                // Duas falhas seguidas: a LCU provavelmente recusou o lote
                // inteiro. Parar evita centenas de requisições inúteis.
                if failures >= 2 {
                    break;
                }
            }
        }
        std::thread::sleep(REMOVE_ALL_DELAY);
    }
    Ok(removed)
}

#[derive(Debug, Clone, Serialize)]
pub struct FriendRemoval {
    pub removed: u32,
    pub failed: Vec<String>,
}

pub fn remove_friends(ids: Vec<String>) -> Result<FriendRemoval> {
    let client = open_client()?;
    let mut seen = HashSet::new();
    let mut removed = 0u32;
    let mut failed = Vec::new();
    for raw in ids.into_iter().take(MAX_FRIEND_REMOVALS) {
        let id = match validate_friend_id(&raw) {
            Ok(id) => id.to_owned(),
            Err(_) => {
                failed.push(raw);
                continue;
            }
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        match remove_friend_from_client(&client, &id) {
            Ok(()) => removed = removed.saturating_add(1),
            Err(_) => failed.push(id),
        }
        std::thread::sleep(REMOVE_ALL_DELAY);
    }
    Ok(FriendRemoval { removed, failed })
}

pub fn challenge_tokens() -> Result<ChallengeTokens> {
    let client = open_client()?;
    challenge_tokens_from_client(&client)
}

fn challenge_tokens_from_client(client: &LcuClient) -> Result<ChallengeTokens> {
    let catalog =
        client.get_with_timeout::<Value>(CHALLENGES_CATALOG_PATH, Duration::from_secs(3))?;
    let summary = client
        .get_optional_with_timeout::<Value>(CHALLENGES_SUMMARY_PATH, Duration::from_secs(3))
        .ok()
        .flatten();
    Ok(build_challenge_tokens(&catalog, summary.as_ref()))
}

fn build_challenge_tokens(catalog: &Value, summary: Option<&Value>) -> ChallengeTokens {
    let mut tokens: HashMap<u64, ChallengeToken> = HashMap::new();
    for (key, entry) in challenge_catalog_entries(catalog) {
        let id = entry
            .get("id")
            .or_else(|| entry.get("challengeId"))
            .and_then(value_u64)
            .or(key)
            .unwrap_or(0);
        if id == 0 {
            continue;
        }
        let level = entry
            .get("level")
            .or_else(|| entry.get("currentLevel"))
            .map(value_to_text)
            .unwrap_or_default();
        if !owned_challenge_level(&level) {
            continue;
        }
        let name = entry
            .get("name")
            .or_else(|| entry.get("localizedName"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Desafio {id}"));
        tokens
            .entry(id)
            .or_insert(ChallengeToken { id, name, level });
    }
    let mut slots = vec![0u64; 3];
    if let Some(summary) = summary {
        if let Some(top) = summary.get("topChallenges").and_then(Value::as_array) {
            for (index, entry) in top.iter().take(3).enumerate() {
                let id = entry
                    .get("challengeId")
                    .or_else(|| entry.get("id"))
                    .and_then(value_u64)
                    .unwrap_or(0);
                slots[index] = id;
                if id == 0 || tokens.contains_key(&id) {
                    continue;
                }
                let level = entry
                    .get("level")
                    .or_else(|| entry.get("currentLevel"))
                    .map(value_to_text)
                    .unwrap_or_default();
                if !owned_challenge_level(&level) {
                    continue;
                }
                let name = entry
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Desafio {id}"));
                tokens.insert(id, ChallengeToken { id, name, level });
            }
        }
        // Versões mais novas do cliente expõem os três ids também como CSV.
        // Preenchemos apenas quando topChallenges não trouxe nenhum slot.
        if slots.iter().all(|id| *id == 0) {
            if let Some(selected) = summary
                .get("selectedChallengesString")
                .and_then(Value::as_str)
            {
                for (index, part) in selected
                    .split(',')
                    .filter(|part| !part.trim().is_empty())
                    .take(3)
                    .enumerate()
                {
                    if let Ok(id) = part.trim().parse::<u64>() {
                        slots[index] = id;
                    }
                }
            }
        }
    }
    let mut tokens: Vec<ChallengeToken> = tokens.into_values().collect();
    // Ordenação estável por nome (case-insensitive) mantém a UI previsível.
    tokens.sort_by_key(|a| a.name.to_lowercase());
    ChallengeTokens { slots, tokens }
}

fn challenge_catalog_entries(value: &Value) -> Vec<(Option<u64>, &Value)> {
    let mut entries = Vec::new();
    match value {
        Value::Array(list) => {
            for entry in list {
                entries.push((None, entry));
            }
        }
        Value::Object(map) => {
            if let Some(list) = map.get("challenges").and_then(Value::as_array) {
                for entry in list {
                    entries.push((None, entry));
                }
            } else {
                for (key, entry) in map {
                    entries.push((key.parse::<u64>().ok(), entry));
                }
            }
        }
        _ => {}
    }
    entries
}

fn owned_challenge_level(level: &str) -> bool {
    let level = level.trim();
    !level.is_empty() && !level.eq_ignore_ascii_case("NONE")
}

fn challenge_titles_from_client(client: &LcuClient) -> Result<ChallengeTitles> {
    let all = client.get_with_timeout::<Value>(TITLES_ALL_PATH, Duration::from_secs(4))?;
    let owned = client
        .get_optional_with_timeout::<Value>(TITLES_LOCAL_PATH, Duration::from_secs(4))
        .ok()
        .flatten();
    let summary = client
        .get_optional_with_timeout::<Value>(CHALLENGES_SUMMARY_PATH, Duration::from_secs(3))
        .ok()
        .flatten();
    let chat = client
        .get_optional_with_timeout::<Value>("/lol-chat/v1/me", Duration::from_secs(3))
        .ok()
        .flatten();
    Ok(build_challenge_titles(
        &all,
        owned.as_ref(),
        summary.as_ref(),
        chat.as_ref(),
    ))
}

pub fn challenge_titles() -> Result<ChallengeTitles> {
    let client = open_client()?;
    challenge_titles_from_client(&client)
}

fn build_challenge_titles(
    all: &Value,
    owned: Option<&Value>,
    summary: Option<&Value>,
    chat: Option<&Value>,
) -> ChallengeTitles {
    let owned_ids = owned.map(owned_title_ids);
    let mut entries: HashMap<String, &Value> = HashMap::new();
    for (key, entry) in title_entries(all) {
        let id = title_id(key.as_deref(), entry);
        if !id.is_empty() {
            entries.entry(id).or_insert(entry);
        }
    }
    if let Some(local) = owned {
        for (key, entry) in title_entries(local) {
            let id = title_id(key.as_deref(), entry);
            if !id.is_empty() {
                entries.entry(id).or_insert(entry);
            }
        }
    }
    let selected = selected_title(summary, chat);
    let mut titles: Vec<ChallengeTitle> = entries
        .into_iter()
        .map(|(id, entry)| ChallengeTitle {
            name: title_name(entry, &id),
            rarity: title_rarity(entry),
            owned: owned_ids
                .as_ref()
                .map(|ids| ids.contains(&id))
                .unwrap_or(true),
            id,
        })
        .collect();
    titles.sort_by(|a, b| {
        b.owned
            .cmp(&a.owned)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    ChallengeTitles { selected, titles }
}

fn title_entries(value: &Value) -> Vec<(Option<String>, &Value)> {
    let mut out = Vec::new();
    match value {
        Value::Array(list) => {
            for entry in list {
                out.push((None, entry));
            }
        }
        Value::Object(map) => {
            if let Some(list) = map.get("titles").and_then(Value::as_array) {
                for entry in list {
                    out.push((None, entry));
                }
            } else if map.values().any(Value::is_object) {
                for (key, entry) in map {
                    out.push((Some(key.clone()), entry));
                }
            } else {
                out.push((None, value));
            }
        }
        _ => {}
    }
    out
}

fn title_id(key: Option<&str>, value: &Value) -> String {
    match value {
        Value::String(text) if !text.trim().is_empty() => return text.trim().to_owned(),
        Value::Number(number) => return number.to_string(),
        _ => {}
    }
    for field in ["contentId", "id", "titleId", "itemId"] {
        match value.get(field) {
            Some(Value::String(text)) if !text.trim().is_empty() => return text.trim().to_owned(),
            Some(Value::Number(number)) => return number.to_string(),
            _ => {}
        }
    }
    key.unwrap_or("").trim().to_owned()
}

fn title_name(value: &Value, id: &str) -> String {
    for field in ["name", "localizedName", "title"] {
        if let Some(name) = value.get(field).and_then(Value::as_str) {
            if !name.trim().is_empty() {
                return name.trim().to_owned();
            }
        }
    }
    if let Some(name) = value
        .get("challengeTitleData")
        .and_then(|data| data.get("name"))
        .and_then(Value::as_str)
    {
        if !name.trim().is_empty() {
            return name.trim().to_owned();
        }
    }
    format!("Título {id}")
}

fn title_rarity(value: &Value) -> String {
    let mut raw = String::new();
    for field in ["rarity", "titleRarity", "quality", "tier", "level"] {
        if let Some(text) = value.get(field).and_then(Value::as_str) {
            if !text.trim().is_empty() {
                raw = text.trim().to_owned();
                break;
            }
        }
    }
    if raw.is_empty() {
        if let Some(text) = value
            .get("challengeTitleData")
            .and_then(|data| data.get("level").or_else(|| data.get("rarity")))
            .and_then(Value::as_str)
        {
            raw = text.trim().to_owned();
        }
    }
    if raw.is_empty() {
        // A LCU não expõe raridade nativa em todos os clientes. O tipo de
        // aquisição é o fallback estável: evento > maestria > desafio > base.
        let acquisition = ["titleAcquisitionType", "acquisitionType"]
            .iter()
            .find_map(|field| value.get(*field).and_then(Value::as_str))
            .or_else(|| {
                value
                    .get("challengeTitleData")
                    .and_then(|data| data.get("titleAcquisitionType"))
                    .and_then(Value::as_str)
            })
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        return match acquisition.as_str() {
            "EVENT" => "legendary",
            "CHAMPION_MASTERY" => "epic",
            "CHALLENGE" => "rare",
            _ => "common",
        }
        .to_owned();
    }
    match raw.to_ascii_uppercase().as_str() {
        "LEGENDARY" | "LENDARIO" | "LENDÁRIO" | "MYTHIC" | "MITICO" | "MÍTICO" | "MASTER"
        | "GRANDMASTER" | "CHALLENGER" => "legendary",
        "EPIC" | "EPICO" | "ÉPICO" | "PLATINUM" | "EMERALD" | "DIAMOND" => "epic",
        "RARE" | "RARO" | "SILVER" | "GOLD" => "rare",
        _ => "common",
    }
    .to_owned()
}

fn owned_title_ids(value: &Value) -> HashSet<String> {
    let mut ids = HashSet::new();
    match value {
        Value::Array(list) => {
            for entry in list {
                collect_title_id(entry, &mut ids);
            }
        }
        Value::Object(map) => {
            if let Some(list) = map.get("titles").and_then(Value::as_array) {
                for entry in list {
                    collect_title_id(entry, &mut ids);
                }
            } else if map.values().any(Value::is_object) {
                for (key, entry) in map {
                    collect_title_id(entry, &mut ids);
                    if !key.trim().is_empty() {
                        ids.insert(key.trim().to_owned());
                    }
                }
            } else {
                collect_title_id(value, &mut ids);
            }
        }
        _ => collect_title_id(value, &mut ids),
    }
    ids
}

fn collect_title_id(value: &Value, ids: &mut HashSet<String>) {
    match value {
        Value::String(text) if !text.trim().is_empty() => {
            ids.insert(text.trim().to_owned());
        }
        Value::Number(number) => {
            ids.insert(number.to_string());
        }
        Value::Object(_) => {
            let id = title_id(None, value);
            if !id.is_empty() {
                ids.insert(id);
            }
        }
        _ => {}
    }
}

fn selected_title(summary: Option<&Value>, chat: Option<&Value>) -> String {
    if let Some(summary) = summary {
        if let Some(title) = challenge_field(summary, &["title"]) {
            let id = title_id(None, title);
            if !id.is_empty() {
                return id;
            }
        }
    }
    if let Some(chat) = chat {
        let lol = chat.get("lol");
        let selected = lol
            .and_then(|value| value.get("playerTitleSelected"))
            .or_else(|| chat.get("playerTitleSelected"));
        if let Some(value) = selected {
            let id = title_id(None, value);
            if !id.is_empty() {
                return id;
            }
        }
        if let Some(Value::String(text)) = lol {
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                if let Some(selected) = value.get("playerTitleSelected") {
                    return title_id(None, selected);
                }
            }
        }
    }
    String::new()
}

fn current_challenge_ids(summary: &Value) -> Vec<u64> {
    if let Some(top) = summary.get("topChallenges").and_then(Value::as_array) {
        let ids: Vec<u64> = top
            .iter()
            .take(3)
            .filter_map(|entry| entry.get("challengeId").and_then(value_u64))
            .filter(|id| *id > 0)
            .collect();
        if !ids.is_empty() {
            return ids;
        }
    }
    summary
        .get("selectedChallengesString")
        .and_then(Value::as_str)
        .map(|text| {
            text.split(',')
                .filter_map(|part| part.trim().parse::<u64>().ok())
                .filter(|id| *id > 0)
                .take(3)
                .collect()
        })
        .unwrap_or_default()
}

pub fn set_challenge_title(title_id: String) -> Result<ChallengeTitles> {
    let title_id = title_id.trim().to_owned();
    // String vazia é válida: é assim que a LCU remove o título do perfil.
    if title_id.len() > 200 || title_id.chars().any(char::is_control) {
        return Err(Error::Invalid("título inválido"));
    }
    let client = open_client()?;
    let summary = client
        .get_optional_with_timeout::<Value>(CHALLENGES_SUMMARY_PATH, Duration::from_secs(3))?
        .ok_or(Error::Lcu("resumo de desafios indisponível"))?;
    let ids = current_challenge_ids(&summary);
    let mut body = challenge_preferences(&summary, &ids)?;
    body["title"] = json!(title_id);
    let (status, _) = client.request_value(Method::POST, CHALLENGES_UPDATE_PATH, Some(&body))?;
    if !status.is_success() {
        return Err(Error::LcuHttp(format!("título: HTTP {status}")));
    }
    challenge_titles_from_client(&client)
}

pub fn set_challenge_tokens(ids: Vec<u64>) -> Result<ChallengeTokens> {
    if ids.len() > 3 {
        return Err(Error::Invalid("no máximo 3 desafios por emblema"));
    }
    let client = open_client()?;
    let summary = client
        .get_optional_with_timeout::<Value>(CHALLENGES_SUMMARY_PATH, Duration::from_secs(3))?
        .ok_or(Error::Lcu("resumo de desafios indisponível"))?;
    let body = challenge_preferences(&summary, &ids)?;
    let (status, _) = client.request_value(Method::POST, CHALLENGES_UPDATE_PATH, Some(&body))?;
    if !status.is_success() {
        return Err(Error::LcuHttp(format!("desafios: HTTP {status}")));
    }
    challenge_tokens_from_client(&client)
}

/// O endpoint de preferências é FULL REPLACE: qualquer campo omitido é
/// apagado no cliente. Por isso o payload sempre parte do resumo atual.
/// Duplicatas são preservadas de propósito (o mesmo token pode ocupar
/// mais de um slot).
fn challenge_field<'a>(summary: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let preferences = summary.get("preferences");
    for source in [preferences, Some(summary)].into_iter().flatten() {
        for key in keys {
            if let Some(value) = source.get(*key) {
                return Some(value);
            }
        }
    }
    None
}

/// O resumo atual devolve o título como objeto; o endpoint de preferências
/// espera o id do título (string). Enviar o objeto inteiro apaga o título.
fn challenge_title(summary: &Value) -> Value {
    match challenge_field(summary, &["title"]) {
        Some(Value::String(title)) => json!(title),
        Some(Value::Object(title)) => {
            for key in ["contentId", "titleId", "id", "itemId"] {
                match title.get(key) {
                    Some(Value::String(value)) if !value.is_empty() => return json!(value),
                    Some(Value::Number(value)) if value.as_i64().unwrap_or(-1) >= 0 => {
                        return json!(value.to_string())
                    }
                    _ => {}
                }
            }
            json!("")
        }
        _ => json!(""),
    }
}

fn challenge_preferences(summary: &Value, ids: &[u64]) -> Result<Value> {
    if ids.len() > 3 {
        return Err(Error::Invalid("no máximo 3 desafios por emblema"));
    }
    let challenge_ids: Vec<u64> = ids.iter().copied().filter(|id| *id > 0).collect();
    Ok(json!({
        // A LCU atual expõe bannerId/crestId no resumo, mas o endpoint de
        // atualização espera bannerAccent/crestBorder. Aceitamos os dois
        // formatos para não apagar a regalia em versões diferentes do cliente.
        "bannerAccent": challenge_field(summary, &["bannerAccent", "bannerId"])
            .cloned()
            .unwrap_or_else(|| json!("")),
        "crestBorder": challenge_field(summary, &["crestBorder", "crestId"])
            .cloned()
            .unwrap_or_else(|| json!("")),
        "prestigeCrestBorderLevel": challenge_field(summary, &["prestigeCrestBorderLevel"])
            .cloned()
            .unwrap_or_else(|| json!(0)),
        "title": challenge_title(summary),
        "challengeIds": challenge_ids,
    }))
}

fn normalize_challenge_level(level: &str) -> Result<&'static str> {
    let normalized = level.trim().to_ascii_uppercase();
    CHALLENGE_LEVELS
        .iter()
        .copied()
        .find(|candidate| *candidate == normalized.as_str())
        .ok_or(Error::Invalid("nível de desafio inválido"))
}

/// Monta o PUT completo de /lol-chat/v1/me preservando todos os campos.
/// O campo "lol" pode vir como objeto ou como string JSON; normalizamos
/// para objeto e mantemos as demais chaves intactas.
fn challenge_level_payload(chat: &Value, level: &str, points: u64) -> Result<Value> {
    let level = normalize_challenge_level(level)?;
    let mut chat = chat
        .as_object()
        .cloned()
        .ok_or(Error::Lcu("perfil de chat indisponível"))?;
    let mut lol = match chat.get("lol").cloned() {
        Some(Value::Object(map)) => map,
        Some(Value::String(text)) => serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default(),
        _ => serde_json::Map::new(),
    };
    lol.insert("challengeCrystalLevel".to_owned(), json!(level));
    lol.insert("challengePoints".to_owned(), json!(points.to_string()));
    chat.insert("lol".to_owned(), Value::Object(lol));
    Ok(Value::Object(chat))
}

pub fn set_challenge_level(level: &str, points: u64) -> Result<()> {
    // Valida antes de abrir o cliente: nenhuma chamada à LCU com entrada ruim.
    let level = normalize_challenge_level(level)?;
    let client = open_client()?;
    let chat: Value = client.get("/lol-chat/v1/me")?;
    let body = challenge_level_payload(&chat, level, points)?;
    let (status, _) = client.request_value(Method::PUT, "/lol-chat/v1/me", Some(&body))?;
    if status.is_success() {
        Ok(())
    } else {
        Err(Error::LcuHttp(format!("nível de desafio: HTTP {status}")))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileVisual {
    pub profile_icon_id: u64,
    pub profile_icon_data: String,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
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

fn ranked_ranks(value: &Value) -> (Option<Rank>, Option<Rank>) {
    let entry = |queue: &str| -> Option<Rank> {
        let ranked = value
            .get("queueMap")
            .and_then(|map| map.get(queue))
            .or_else(|| value.get(queue))?;
        let tier = ranked.get("tier").and_then(Value::as_str).unwrap_or("");
        if tier.is_empty() || tier.eq_ignore_ascii_case("NA") {
            return None;
        }
        Some(Rank {
            queue: queue.to_owned(),
            tier: tier.to_owned(),
            division: ranked
                .get("division")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            lp: ranked.get("leaguePoints").and_then(value_u64).unwrap_or(0) as u32,
            wins: ranked.get("wins").and_then(value_u64).unwrap_or(0) as u32,
            losses: ranked.get("losses").and_then(value_u64).unwrap_or(0) as u32,
            provisional: ranked
                .get("isProvisional")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    };
    (entry("RANKED_SOLO_5x5"), entry("RANKED_FLEX_SR"))
}

pub fn profile_visual() -> Result<ProfileVisual> {
    let client = open_client()?;
    let summoner: Value = client.get("/lol-summoner/v1/current-summoner")?;
    let profile_icon_id = summoner
        .get("profileIconId")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let (solo, flex) = client
        .get_optional::<Value>("/lol-ranked/v1/current-ranked-stats")
        .ok()
        .flatten()
        .as_ref()
        .map(ranked_ranks)
        .unwrap_or((None, None));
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
            solo,
            flex,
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
        solo,
        flex,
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

pub(crate) fn profile_icon_data(client: &LcuClient, id: u64) -> String {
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
    let local_cell = value
        .get("localPlayerCellId")
        .and_then(value_i64)
        .unwrap_or(-1);
    let my_champion_id = my_team_member(value, local_cell)
        .and_then(|member| member.get("championId"))
        .and_then(value_i64)
        .filter(|id| *id > 0)
        .unwrap_or(0);
    let actions = collect_my_actions(value, local_cell);
    let champion = |id: i64| {
        if id > 0 {
            Some(champion_name(names, id))
        } else {
            None
        }
    };
    ChampSelectSummary {
        active: true,
        my_champion: champion(my_champion_id),
        my_pick: champion(actions.pick_champion_id),
        my_ban: champion(actions.ban_champion_id),
        my_turn: actions.in_progress,
    }
}

fn parse_champ_select_state(
    session: &Value,
    names: &HashMap<i64, String>,
    pickable: &[i64],
) -> ChampSelectState {
    let local_cell = session
        .get("localPlayerCellId")
        .and_then(value_i64)
        .unwrap_or(-1);
    let member = my_team_member(session, local_cell);
    let my_champion_id = member
        .and_then(|member| member.get("championId"))
        .and_then(value_i64)
        .filter(|id| *id > 0)
        .unwrap_or(0);
    let my_role = member
        .and_then(|member| member.get("assignedPosition"))
        .and_then(Value::as_str)
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .filter(|role| CHAMP_SELECT_ROLES.contains(&role.as_str()))
        .unwrap_or_default();
    let actions = collect_my_actions(session, local_cell);
    // O pick da ação manda; o campeão de myTeam cobre o hover enquanto a
    // ação ainda está sem championId.
    let pick_champion_id = if actions.pick_champion_id > 0 {
        actions.pick_champion_id
    } else {
        my_champion_id
    };
    let team_champion_ids = |key: &str| {
        session
            .get(key)
            .and_then(Value::as_array)
            .map(|team| {
                let mut seen = HashSet::new();
                team.iter()
                    .filter_map(|member| member.get("championId").and_then(value_i64))
                    .filter(|id| *id > 0 && seen.insert(*id))
                    .collect()
            })
            .unwrap_or_default()
    };
    let ally_hover_ids = team_champion_ids("myTeam");
    let enemy_hover_ids = team_champion_ids("theirTeam");
    let timer_ms = session
        .pointer("/timer/adjustedTimeLeftInPhase")
        .and_then(value_i64)
        .unwrap_or(0);
    ChampSelectState {
        active: true,
        phase: "ChampSelect".to_owned(),
        game_id: session.get("gameId").and_then(value_i64).unwrap_or(0),
        local_cell_id: local_cell,
        my_role,
        my_champion_id,
        my_champion: champion_name_or_empty(names, my_champion_id),
        my_pick_action_id: actions.pick_action_id,
        my_ban_action_id: actions.ban_action_id,
        my_pick: champion_name_or_empty(names, pick_champion_id),
        my_ban: champion_name_or_empty(names, actions.ban_champion_id),
        my_turn: actions.in_progress,
        pickable_ids: pickable.to_vec(),
        banned_ids: parse_banned_ids(session),
        ally_hover_ids,
        enemy_hover_ids,
        timer_ms,
    }
}

fn champion_name_or_empty(names: &HashMap<i64, String>, id: i64) -> String {
    if id > 0 {
        champion_name(names, id)
    } else {
        String::new()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MyActions {
    pick_action_id: i64,
    ban_action_id: i64,
    pick_champion_id: i64,
    ban_champion_id: i64,
    in_progress: bool,
}

fn better_action(current_rank: u8, current_champion: i64, rank: u8, champion: i64) -> bool {
    rank > current_rank || (rank == current_rank && current_champion == 0 && champion > 0)
}

/// Percorre as ações do champ select (a LCU devolve arrays aninhados) e
/// escolhe a ação mais relevante do jogador local: em progresso, depois
/// pendente, depois concluída. Nunca assume que o array é plano.
fn collect_my_actions(session: &Value, local_cell: i64) -> MyActions {
    let mut result = MyActions::default();
    if local_cell < 0 {
        return result;
    }
    let mut pick_rank = 0u8;
    let mut ban_rank = 0u8;
    for action in lcu_actions(session) {
        if action.get("actorCellId").and_then(value_i64) != Some(local_cell) {
            continue;
        }
        let kind = action.get("type").and_then(Value::as_str).unwrap_or("");
        if kind != "pick" && kind != "ban" {
            continue;
        }
        let completed = action
            .get("completed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let in_progress = action
            .get("isInProgress")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            && !completed;
        if in_progress {
            result.in_progress = true;
        }
        // Ação sem id ainda serve para exibir o campeão escolhido; o id 0
        // apenas indica que a automação não pode agir nela.
        let id = action
            .get("id")
            .and_then(value_i64)
            .filter(|id| *id > 0)
            .unwrap_or(0);
        let champion = action
            .get("championId")
            .and_then(value_i64)
            .filter(|id| *id > 0)
            .unwrap_or(0);
        let rank = if in_progress {
            3
        } else if !completed {
            2
        } else {
            1
        };
        // A automação só recebe id quando a ação é realmente do jogador
        // agora. Planejar cedo demais fazia o PATCH virar hover e o POST de
        // confirmação ser recusado pela LCU.
        let actionable_id = if in_progress { id } else { 0 };
        if kind == "pick" {
            if better_action(pick_rank, result.pick_champion_id, rank, champion) {
                pick_rank = rank;
                result.pick_action_id = actionable_id;
                result.pick_champion_id = champion;
            }
        } else if better_action(ban_rank, result.ban_champion_id, rank, champion) {
            ban_rank = rank;
            result.ban_action_id = actionable_id;
            result.ban_champion_id = champion;
        }
    }
    result
}

fn lcu_actions(session: &Value) -> Vec<&Value> {
    let mut actions = Vec::new();
    if let Some(groups) = session.get("actions").and_then(Value::as_array) {
        for group in groups {
            match group {
                Value::Array(items) => actions.extend(items.iter()),
                Value::Object(_) => actions.push(group),
                _ => {}
            }
        }
    }
    actions
}

fn find_action(session: &Value, action_id: i64) -> Option<&Value> {
    lcu_actions(session)
        .into_iter()
        .find(|action| action.get("id").and_then(value_i64) == Some(action_id))
}

fn my_team_member(session: &Value, local_cell: i64) -> Option<&Value> {
    if local_cell < 0 {
        return None;
    }
    session
        .get("myTeam")
        .and_then(Value::as_array)
        .and_then(|team| {
            team.iter()
                .find(|member| member.get("cellId").and_then(value_i64) == Some(local_cell))
        })
}

fn parse_banned_ids(session: &Value) -> Vec<i64> {
    let mut banned = Vec::new();
    let mut seen = HashSet::new();
    for key in ["myTeamBans", "theirTeamBans"] {
        let Some(list) = session
            .pointer(&format!("/bans/{key}"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for value in list {
            if let Some(id) = value_i64(value).filter(|id| *id > 0) {
                if seen.insert(id) {
                    banned.push(id);
                }
            }
        }
    }
    banned
}

fn owned_champion_ids(client: &LcuClient) -> Vec<i64> {
    client
        .get_with_timeout::<Value>(
            "/lol-champions/v1/owned-champions-minimal",
            Duration::from_secs(2),
        )
        .map(|value| owned_champion_ids_from(&value))
        .unwrap_or_default()
}

fn owned_champion_ids_from(value: &Value) -> Vec<i64> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    if let Some(owned) = value.as_array() {
        for champion in owned {
            if let Some(id) = champion.get("id").and_then(value_i64) {
                if id > 0 && seen.insert(id) {
                    ids.push(id);
                }
            }
        }
    }
    ids.sort_unstable();
    ids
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
        champion_id: champion_id.max(0) as u64,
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
    if let Ok(owned) =
        client.get_with_timeout::<Value>("/lol-champions/v1/owned-champions-minimal", timeout)
    {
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
    type ChallengeCache = Mutex<Option<(Instant, HashMap<i64, String>)>>;
    static CACHE: OnceLock<ChallengeCache> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((loaded_at, names)) = guard.as_ref() {
            if loaded_at.elapsed() < Duration::from_secs(600) {
                return names.clone();
            }
        }
    }
    let names = champion_names(client);
    if !names.is_empty() {
        let mut guard = cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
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

fn value_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_i64().and_then(|id| u64::try_from(id).ok()))
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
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
            when.method(GET).path("/lol-ranked/v1/current-ranked-stats");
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
        let overview = overview_from_client(&client, Duration::from_millis(400)).unwrap();
        assert!(
            started.elapsed() < Duration::from_millis(1200),
            "overview excedeu o orçamento: {:?}",
            started.elapsed()
        );
        assert!(overview.connected);
        assert!(overview.degraded.contains(&"ranked".to_owned()));
        assert_eq!(
            overview.summoner.as_ref().map(|s| s.name.as_str()),
            Some("Teste#BR1")
        );
    }

    fn fixture(name: &str) -> Value {
        let text = match name {
            "summoner" => include_str!("../../tests/fixtures/lcu/summoner.json"),
            "ranked" => include_str!("../../tests/fixtures/lcu/ranked.json"),
            "owned-champions" => include_str!("../../tests/fixtures/lcu/owned-champions.json"),
            "match-history" => include_str!("../../tests/fixtures/lcu/match-history.json"),
            "champ-select" => include_str!("../../tests/fixtures/lcu/champ-select.json"),
            "challenge-catalog" => {
                include_str!("../../tests/fixtures/lcu/challenge-catalog.json")
            }
            "challenge-summary" => {
                include_str!("../../tests/fixtures/lcu/challenge-summary.json")
            }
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
            when.method(GET).path("/lol-ranked/v1/current-ranked-stats");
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
        let overview = overview_from_client(&client, Duration::from_millis(800)).unwrap();
        assert!(overview.connected);
        assert!(overview.summoner.is_none());
        assert_eq!(overview.phase, "Lobby");
        assert!(overview.degraded.is_empty(), "{:?}", overview.degraded);
    }

    #[test]
    fn contract_match_fixture_reports_champion_id() {
        let history = fixture("match-history");
        let game = history
            .pointer("/games/games/0")
            .expect("primeiro jogo do fixture");
        let matched = parse_match(game, Some(0), &fixture_names()).expect("partida");
        assert_eq!(matched.champion_id, 203);
    }

    #[test]
    fn champ_select_state_exposes_actions_role_and_bans() {
        let value = fixture("champ-select");
        let names = fixture_names();
        let pickable = owned_champion_ids_from(&fixture("owned-champions"));
        let state = parse_champ_select_state(&value, &names, &pickable);
        assert!(state.active);
        assert_eq!(state.phase, "ChampSelect");
        assert_eq!(state.game_id, 0);
        assert_eq!(state.local_cell_id, 2);
        assert_eq!(state.my_role, "middle");
        assert_eq!(state.my_champion_id, 64);
        assert_eq!(state.my_champion, "Lee Sin");
        assert_eq!(state.my_pick_action_id, 12);
        // O ban já foi concluído; não deve ser reenviado pela automação.
        assert_eq!(state.my_ban_action_id, 0);
        assert_eq!(state.my_pick, "Lee Sin");
        assert_eq!(state.my_ban, "Annie");
        assert!(state.my_turn);
        assert_eq!(state.banned_ids, vec![1, 157, 3]);
        assert_eq!(state.ally_hover_ids, vec![121, 64]);
        assert!(state.enemy_hover_ids.is_empty());
        let mut enemy_value = value.clone();
        enemy_value["theirTeam"][0]["championId"] = json!(203);
        let enemy_state = parse_champ_select_state(&enemy_value, &names, &pickable);
        assert_eq!(enemy_state.enemy_hover_ids, vec![203]);
        assert_eq!(state.timer_ms, 17000);
        assert!(state.pickable_ids.contains(&64));
        assert!(state.pickable_ids.contains(&121));
        assert!(state.pickable_ids.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn champ_select_state_is_idle_when_session_is_404() {
        let server = MockServer::start();
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(404);
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let state = champ_select_state_from_client(&client).expect("estado idle");
        assert!(!state.active);
        assert_eq!(state.phase, "Idle");
        assert_eq!(state.local_cell_id, -1);
        assert!(state.pickable_ids.is_empty());
        assert_eq!(state.my_pick_action_id, 0);
    }

    #[test]
    fn champ_select_action_refuses_action_from_other_player() {
        let server = MockServer::start();
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(200).json_body(json!({
                "localPlayerCellId": 2,
                "actions": [[{
                    "id": 12,
                    "actorCellId": 3,
                    "type": "pick",
                    "championId": 0,
                    "completed": false
                }]]
            }));
        });
        let patch = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH)
                .path("/lol-champ-select/v1/session/actions/12");
            then.status(200);
        });
        let complete = server.mock(|when, then| {
            when.method(POST)
                .path("/lol-champ-select/v1/session/actions/12/complete");
            then.status(200);
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let error = champ_select_action_from_client(&client, 12, 64, true).unwrap_err();
        assert!(error.to_string().contains("outro jogador"), "{error}");
        patch.assert_hits(0);
        complete.assert_hits(0);
    }

    #[test]
    fn champ_select_action_confirm_is_idempotent() {
        let server = MockServer::start();
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(200).json_body(json!({
                "localPlayerCellId": 2,
                "actions": [[{
                    "id": 12,
                    "actorCellId": 2,
                    "type": "pick",
                    "championId": 64,
                    "completed": true
                }]]
            }));
        });
        let patch = server.mock(|when, then| {
            when.method(httpmock::Method::PATCH)
                .path("/lol-champ-select/v1/session/actions/12");
            then.status(200);
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        champ_select_action_from_client(&client, 12, 64, true).unwrap();
        patch.assert_hits(0);
    }

    #[test]
    fn champ_select_action_refuses_stale_completed_pick() {
        let server = MockServer::start();
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-champ-select/v1/session");
            then.status(200).json_body(json!({
                "localPlayerCellId": 2,
                "actions": [[{
                    "id": 12,
                    "actorCellId": 2,
                    "type": "pick",
                    "championId": 64,
                    "completed": true
                }]]
            }));
        });
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let error = champ_select_action_from_client(&client, 12, 99, true).unwrap_err();
        assert!(error.to_string().contains("outro campeão"), "{error}");
    }

    #[test]
    fn champ_select_action_rejects_invalid_ids() {
        // A validação acontece antes de qualquer requisição: URL inválida
        // de propósito para provar que nenhuma chamada é feita.
        let client = LcuClient::for_test("http://127.0.0.1:1", "teste").unwrap();
        assert!(champ_select_action_from_client(&client, 0, 64, true).is_err());
        assert!(champ_select_action_from_client(&client, -1, 64, true).is_err());
        assert!(champ_select_action_from_client(&client, 12, 0, true).is_err());
        assert!(champ_select_action_from_client(&client, 12, -5, true).is_err());
    }

    #[test]
    fn challenge_preferences_preserve_fields_and_duplicate_ids() {
        let summary = fixture("challenge-summary");
        let body = challenge_preferences(&summary, &[101, 202, 101]).expect("payload");
        assert_eq!(body.get("bannerAccent"), Some(&json!("3")));
        assert_eq!(body.get("crestBorder"), Some(&json!("2")));
        assert_eq!(body.get("prestigeCrestBorderLevel"), Some(&json!(16)));
        assert_eq!(body.get("title"), Some(&json!("title_local_1")));
        assert_eq!(body.get("challengeIds"), Some(&json!([101, 202, 101])));
    }

    #[test]
    fn title_rarity_uses_acquisition_fallback() {
        assert_eq!(
            title_rarity(&json!({ "titleAcquisitionType": "EVENT" })),
            "legendary"
        );
        assert_eq!(
            title_rarity(&json!({ "titleAcquisitionType": "CHAMPION_MASTERY" })),
            "epic"
        );
        assert_eq!(
            title_rarity(&json!({ "titleAcquisitionType": "CHALLENGE" })),
            "rare"
        );
        assert_eq!(
            title_rarity(&json!({ "titleAcquisitionType": "DEFAULT" })),
            "common"
        );
        assert_eq!(title_rarity(&json!({ "rarity": "EPIC" })), "epic");
    }

    #[test]
    fn selected_title_accepts_scalar_and_object_payloads() {
        let summary = fixture("challenge-summary");
        assert_eq!(selected_title(Some(&summary), None), "title_local_1");
        let scalar = json!({ "title": 42 });
        assert_eq!(selected_title(Some(&scalar), None), "42");
        let object = json!({ "title": { "contentId": "99" } });
        assert_eq!(selected_title(Some(&object), None), "99");
    }

    #[test]
    fn challenge_preferences_reject_more_than_three_slots() {
        let summary = fixture("challenge-summary");
        assert!(challenge_preferences(&summary, &[1, 2, 3, 4]).is_err());
    }

    #[test]
    fn challenge_tokens_keep_duplicate_slots_and_owned_catalog() {
        let catalog = fixture("challenge-catalog");
        let summary = fixture("challenge-summary");
        let tokens = build_challenge_tokens(&catalog, Some(&summary));
        assert_eq!(tokens.slots, vec![101, 202, 101]);
        assert_eq!(tokens.slots.len(), 3);
        let ids: Vec<u64> = tokens.tokens.iter().map(|token| token.id).collect();
        assert!(ids.contains(&101));
        assert!(ids.contains(&202));
        assert!(ids.contains(&404));
        assert!(!ids.contains(&303), "NONE não é token possuído");
        let alpha = tokens
            .tokens
            .iter()
            .find(|token| token.id == 101)
            .expect("token 101");
        assert_eq!(alpha.level, "GOLD");
        assert_eq!(alpha.name, "Desafio Alpha");
        let unnamed = tokens
            .tokens
            .iter()
            .find(|token| token.id == 404)
            .expect("token 404");
        assert_eq!(unnamed.name, "Desafio 404");
    }

    #[test]
    fn challenge_tokens_accept_array_catalog() {
        let catalog = json!([
            {"id": 7, "name": "Zeta", "level": "IRON"},
            {"challengeId": 3, "name": "Alfa", "level": "BRONZE"},
            {"id": 9, "name": "Oculto", "level": "NONE"}
        ]);
        let tokens = build_challenge_tokens(&catalog, None);
        assert_eq!(tokens.slots, vec![0, 0, 0]);
        assert_eq!(tokens.tokens.len(), 2);
        assert_eq!(tokens.tokens[0].name, "Alfa");
        assert_eq!(tokens.tokens[1].name, "Zeta");
    }

    #[test]
    fn challenge_level_payload_parses_lol_string_and_preserves_chat() {
        let chat = json!({
            "availability": "online",
            "statusMessage": "teste",
            "lol": r#"{"challengeCrystalLevel":"NONE","challengePoints":"0","extra":7}"#
        });
        let payload = challenge_level_payload(&chat, "GOLD", 1234).expect("payload");
        assert_eq!(payload.get("availability"), Some(&json!("online")));
        assert_eq!(payload.get("statusMessage"), Some(&json!("teste")));
        let lol = payload
            .get("lol")
            .and_then(Value::as_object)
            .expect("lol objeto");
        assert_eq!(lol.get("challengeCrystalLevel"), Some(&json!("GOLD")));
        assert_eq!(lol.get("challengePoints"), Some(&json!("1234")));
        assert_eq!(lol.get("extra"), Some(&json!(7)));
    }

    #[test]
    fn challenge_level_rejects_unknown_level() {
        assert!(normalize_challenge_level("WOOD").is_err());
        assert!(challenge_level_payload(&json!({}), "WOOD", 1).is_err());
        assert_eq!(normalize_challenge_level(" gold ").unwrap(), "GOLD");
    }

    #[test]
    fn friend_removal_rejects_invalid_ids() {
        for id in ["", "   ", "abc/def", "a b", "id;drop", "../x"] {
            assert!(
                remove_friend(id).is_err(),
                "id deveria ser recusado: {id:?}"
            );
        }
        assert!(remove_friend(&"a".repeat(65)).is_err());
    }

    #[test]
    fn friends_parse_tolerates_missing_fields() {
        let list = vec![
            json!({"id": "1", "name": "", "gameName": "Teste", "gameTag": "BR1", "availability": "offline"}),
            json!({"id": 2, "availability": "online", "icon": "42"}),
            json!({"availability": "online"}),
        ];
        let friends = parse_friends(&list);
        assert_eq!(friends.len(), 2);
        assert_eq!(friends[0].id, "2");
        assert_eq!(friends[0].name, "Amigo");
        assert_eq!(friends[0].icon, 42);
        assert!(friends[0].is_online);
        assert_eq!(friends[1].id, "1");
        assert_eq!(friends[1].name, "Teste#BR1");
        assert!(!friends[1].is_online);
    }

    #[test]
    fn presence_validation_rejects_unknown_value() {
        assert!(set_presence("invisible").is_err());
        assert!(set_presence("").is_err());
    }

    /// Replay de champ selects reais gravados com `tools/lcu-recorder`.
    /// Cada sessão (evento do WebSocket ou snapshot REST) passa pelo mesmo
    /// parser da automação, e as invariantes abaixo precisam valer em todas.
    /// Sem capturas na pasta, o teste não tem o que checar e passa.
    #[test]
    fn real_champ_select_captures_satisfy_parser_invariants() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lcu/captures");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        let names = fixture_names();
        let pickable = owned_champion_ids_from(&fixture("owned-champions"));
        let mut checked = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("captura legível");
            for (n, line) in text.lines().enumerate() {
                let Ok(record) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                // Formato do gravador ({"t":"ws"|"snap", "uri", "data"}) ou
                // frame WAMP cru ([8, topic, {"uri", "data"}]).
                let (uri, session) = if record.is_array() {
                    (record.pointer("/2/uri"), record.pointer("/2/data"))
                } else if matches!(
                    record.get("t").and_then(Value::as_str),
                    Some("ws") | Some("snap")
                ) {
                    (record.get("uri"), record.get("data"))
                } else {
                    continue;
                };
                if uri.and_then(Value::as_str) != Some("/lol-champ-select/v1/session") {
                    continue;
                }
                let Some(session) = session.filter(|s| s.is_object()) else {
                    continue;
                };
                let at = format!("{}:{}", path.display(), n + 1);
                let state = parse_champ_select_state(session, &names, &pickable);
                checked += 1;
                let local = session
                    .get("localPlayerCellId")
                    .and_then(value_i64)
                    .unwrap_or(-1);
                assert_eq!(state.local_cell_id, local, "{at}: célula local");
                for (kind, id) in [
                    ("pick", state.my_pick_action_id),
                    ("ban", state.my_ban_action_id),
                ] {
                    if id == 0 {
                        continue;
                    }
                    let action = find_action(session, id)
                        .unwrap_or_else(|| panic!("{at}: ação {kind} {id} não existe"));
                    assert_eq!(
                        action.get("actorCellId").and_then(value_i64),
                        Some(local),
                        "{at}: ação {kind} {id} não é do jogador local"
                    );
                    assert_eq!(
                        action.get("type").and_then(Value::as_str),
                        Some(kind),
                        "{at}: ação {id} tem tipo errado"
                    );
                }
                if state.my_turn {
                    let in_progress = lcu_actions(session).into_iter().any(|a| {
                        a.get("actorCellId").and_then(value_i64) == Some(local)
                            && a.get("isInProgress").and_then(Value::as_bool) == Some(true)
                    });
                    assert!(in_progress, "{at}: my_turn sem ação em andamento");
                }
                assert!(state.timer_ms >= 0, "{at}: timer negativo");
            }
        }
        eprintln!("capturas reais: {checked} sessões de champ select verificadas");
    }
}
