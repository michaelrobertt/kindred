use std::collections::HashMap;
use std::time::Duration;

use chrono::Utc;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::lcu::client::LcuClient;
use crate::lcu::lockfile::{league_lockfile, riot_lockfile, Lockfile};
use crate::model::{Account, Provenanced, Rank};

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub game_version: Option<String>,
    pub region: Option<String>,
    pub locale: Option<String>,
    pub display_name: Option<String>,
    pub tag_line: Option<String>,
    pub level: Option<u32>,
    pub profile_icon_id: Option<u32>,
    pub profile_icon_data: Option<String>,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    pub puuid_hash: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct SyncReport {
    pub identity_bound: bool,
    pub riot_id: bool,
    pub server: bool,
    pub level: bool,
    pub solo: bool,
    pub flex: bool,
}

#[derive(Deserialize, Default)]
struct Summoner {
    #[serde(rename = "displayName", default)]
    display_name: String,
    #[serde(rename = "tagLine", default)]
    tag_line: String,
    #[serde(rename = "summonerLevel", default)]
    level: Option<u32>,
    #[serde(rename = "profileIconId", default)]
    profile_icon_id: Option<u32>,
    #[serde(default)]
    puuid: String,
}

#[derive(Deserialize, Default)]
struct RegionLocale {
    #[serde(default)]
    region: String,
    #[serde(default)]
    locale: String,
}

#[derive(Deserialize, Default)]
struct RankedStats {
    #[serde(rename = "queueMap", default)]
    queue_map: HashMap<String, RankedEntry>,
}

#[derive(Deserialize, Default)]
struct RankedEntry {
    #[serde(default)]
    tier: String,
    #[serde(default)]
    division: String,
    #[serde(rename = "leaguePoints", default)]
    lp: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    losses: u32,
    #[serde(rename = "isProvisional", default)]
    provisional: bool,
}

impl RankedEntry {
    fn to_rank(&self, queue: &str) -> Rank {
        Rank {
            queue: queue.to_owned(),
            tier: self.tier.clone(),
            division: self.division.clone(),
            lp: self.lp,
            wins: self.wins,
            losses: self.losses,
            provisional: self.provisional,
        }
    }
}

pub fn detect_league(timeout: Duration) -> Result<(Lockfile, LcuClient)> {
    let path = league_lockfile().ok_or(Error::Lcu("lockfile do League ausente"))?;
    detect_from(&path, timeout)
}

pub fn detect_riot(timeout: Duration) -> Result<(Lockfile, LcuClient)> {
    let path = riot_lockfile().ok_or(Error::Lcu("lockfile do Riot ausente"))?;
    detect_from(&path, timeout)
}

fn detect_from(path: &std::path::Path, timeout: Duration) -> Result<(Lockfile, LcuClient)> {
    let lock = Lockfile::read(path)?;
    if !lock.is_alive() {
        return Err(Error::StaleLockfile);
    }
    let client = LcuClient::new(&lock)?;
    if !client.wait_ready(timeout) {
        return Err(Error::Lcu("LCU não respondeu a tempo"));
    }
    Ok((lock, client))
}

pub fn fetch_snapshot(client: &LcuClient) -> Result<Snapshot> {
    let game_version = client.get_optional::<String>("/lol-patch/v1/game-version")?;
    let region_locale = client.get_optional::<RegionLocale>("/riotclient/region-locale")?;
    let summoner = client
        .get_optional::<Summoner>("/lol-summoner/v1/current-summoner")?
        .ok_or(Error::Lcu("sessão do League não autenticada"))?;
    if summoner.puuid.is_empty() {
        return Err(Error::Lcu("LCU não retornou identidade verificável"));
    }
    let ranked = client.get_optional::<RankedStats>("/lol-ranked/v1/current-ranked-stats")?;
    let (solo, flex) = match ranked {
        Some(stats) => {
            let solo = stats
                .queue_map
                .get("RANKED_SOLO_5x5")
                .map(|e| e.to_rank("RANKED_SOLO_5x5"));
            let flex = stats
                .queue_map
                .get("RANKED_FLEX_SR")
                .map(|e| e.to_rank("RANKED_FLEX_SR"));
            (solo, flex)
        }
        None => (None, None),
    };
    Ok(Snapshot {
        game_version,
        region: region_locale
            .as_ref()
            .map(|r| r.region.clone())
            .filter(|s| !s.is_empty()),
        locale: region_locale
            .as_ref()
            .map(|r| r.locale.clone())
            .filter(|s| !s.is_empty()),
        display_name: (!summoner.display_name.is_empty()).then(|| summoner.display_name.clone()),
        tag_line: (!summoner.tag_line.is_empty()).then(|| summoner.tag_line.clone()),
        level: summoner.level,
        profile_icon_id: summoner.profile_icon_id,
        profile_icon_data: summoner
            .profile_icon_id
            .map(|id| crate::lcu::live::profile_icon_data(client, id as u64))
            .filter(|data| !data.is_empty()),
        solo,
        flex,
        puuid_hash: Some(hash_puuid(&summoner.puuid)),
    })
}

pub fn hash_puuid(puuid: &str) -> String {
    let digest = Sha256::digest(puuid.as_bytes());
    hex::encode(digest)
}

pub fn apply_snapshot(
    account: &mut Account,
    snapshot: &Snapshot,
    bind: bool,
) -> Result<SyncReport> {
    let now = Utc::now();
    let mut report = SyncReport::default();
    let current_hash = snapshot
        .puuid_hash
        .clone()
        .ok_or(Error::Lcu("LCU não retornou identidade verificável"))?;
    match account.puuid_hash.as_deref() {
        None => {
            if !bind {
                return Err(Error::ConfirmationRequired);
            }
            account.puuid_hash = Some(current_hash);
            report.identity_bound = true;
        }
        Some(existing) if existing != current_hash => {
            return Err(Error::Invalid(
                "a conta logada na LCU não corresponde à conta vinculada",
            ));
        }
        Some(_) => {}
    }
    let version = snapshot.game_version.clone();
    if let (Some(name), Some(tag)) = (snapshot.display_name.as_ref(), snapshot.tag_line.as_ref()) {
        account.riot_id = Some(Provenanced::lcu(format!("{name}#{tag}"), version.clone()));
        report.riot_id = true;
    }
    if let Some(region) = snapshot.region.as_ref() {
        account.server = Some(Provenanced::lcu(region.clone(), version.clone()));
        report.server = true;
    }
    if let Some(level) = snapshot.level {
        account.level = Some(Provenanced::lcu(level, version.clone()));
        report.level = true;
    }
    if let Some(icon_id) = snapshot.profile_icon_id {
        account.profile_icon_id = Some(Provenanced::lcu(icon_id, version.clone()));
    }
    if let Some(icon_data) = snapshot.profile_icon_data.as_ref() {
        account.profile_icon_data = Some(icon_data.clone());
    }
    if let Some(solo) = snapshot.solo.as_ref() {
        account.solo = Some(Provenanced::lcu(solo.clone(), version.clone()));
        report.solo = true;
    }
    if let Some(flex) = snapshot.flex.as_ref() {
        account.flex = Some(Provenanced::lcu(flex.clone(), version.clone()));
        report.flex = true;
    }
    account.last_sync_at = Some(now);
    account.touch();
    Ok(report)
}

pub fn platform_id(region: &str) -> Result<&'static str> {
    let id = match region.to_ascii_uppercase().as_str() {
        "BR" => "BR1",
        "NA" => "NA1",
        "EUW" => "EUW1",
        "EUNE" => "EUN1",
        "KR" => "KR",
        "JP" => "JP1",
        "OCE" => "OC1",
        "TR" => "TR1",
        "RU" => "RU",
        "LAN" => "LA1",
        "LAS" => "LA2",
        "PH" => "PH2",
        "SG" => "SG2",
        "TH" => "TH2",
        "TW" => "TW2",
        "VN" => "VN2",
        "ME" => "ME1",
        _ => return Err(Error::Invalid("região sem platformId conhecido")),
    };
    Ok(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Account, SecretString};
    use httpmock::prelude::*;
    use serde_json::json;

    fn server_with_snapshot() -> MockServer {
        let server = MockServer::start();
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-patch/v1/game-version");
            then.status(200)
                .json_body(json!("16.23.8418428+branch.releases-16-23"));
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/riotclient/region-locale");
            then.status(200)
                .json_body(json!({"locale":"en_US","region":"BR"}));
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-summoner/v1/current-summoner");
            then.status(200).json_body(json!({
                "displayName": "Teste",
                "tagLine": "BR1",
                "summonerLevel": 94,
                "puuid": "puuid-de-teste"
            }));
        });
        let _ = server.mock(|when, then| {
            when.method(GET).path("/lol-ranked/v1/current-ranked-stats");
            then.status(200).json_body(json!({
                "highestRankedEntry": {
                    "queueType": "RANKED_FLEX_SR",
                    "tier": "EMERALD", "division": "I", "leaguePoints": 85,
                    "wins": 32, "losses": 18, "isProvisional": false
                },
                "queueMap": {
                    "RANKED_SOLO_5x5": {
                        "queueType": "RANKED_SOLO_5x5",
                        "tier": "EMERALD", "division": "I", "leaguePoints": 65,
                        "wins": 17, "losses": 19, "isProvisional": false
                    },
                    "RANKED_FLEX_SR": {
                        "queueType": "RANKED_FLEX_SR",
                        "tier": "EMERALD", "division": "I", "leaguePoints": 85,
                        "wins": 32, "losses": 18, "isProvisional": false
                    }
                }
            }));
        });
        server
    }

    #[test]
    fn snapshot_uses_queue_map_not_highest() {
        let server = server_with_snapshot();
        let client = LcuClient::for_test(server.base_url().as_str(), "teste").unwrap();
        let snapshot = fetch_snapshot(&client).unwrap();
        let solo = snapshot.solo.unwrap();
        assert_eq!(solo.queue, "RANKED_SOLO_5x5");
        assert_eq!(solo.lp, 65);
        assert_eq!(solo.wins, 17);
        assert_eq!(solo.losses, 19);
        let flex = snapshot.flex.unwrap();
        assert_eq!(flex.lp, 85);
        assert_eq!(snapshot.level, Some(94));
        assert_eq!(snapshot.region.as_deref(), Some("BR"));
        assert_ne!(snapshot.puuid_hash.as_deref(), Some("puuid-de-teste"));
    }

    #[test]
    fn apply_requires_bind_then_rejects_other_identity() {
        let snapshot = Snapshot {
            game_version: Some("16.23".to_owned()),
            region: Some("BR".to_owned()),
            locale: Some("en_US".to_owned()),
            display_name: Some("Teste".to_owned()),
            tag_line: Some("BR1".to_owned()),
            level: Some(94),
            profile_icon_id: None,
            profile_icon_data: None,
            solo: Some(Rank {
                queue: "RANKED_SOLO_5x5".to_owned(),
                tier: "EMERALD".to_owned(),
                division: "I".to_owned(),
                lp: 65,
                wins: 17,
                losses: 19,
                provisional: false,
            }),
            flex: None,
            puuid_hash: Some(hash_puuid("p1")),
        };
        let mut account = Account::new(
            "teste@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Teste".to_owned(),
        );
        assert!(matches!(
            apply_snapshot(&mut account, &snapshot, false),
            Err(Error::ConfirmationRequired)
        ));
        let report = apply_snapshot(&mut account, &snapshot, true).unwrap();
        assert!(report.identity_bound);
        assert_eq!(account.riot_id.as_ref().unwrap().value, "Teste#BR1");
        assert_eq!(account.solo.as_ref().unwrap().value.lp, 65);
        assert!(account.puuid_hash.is_some());

        let mut other = Account::new(
            "outra@example.invalid".to_owned(),
            SecretString::from("segredo"),
            "Outra".to_owned(),
        );
        other.puuid_hash = Some(hash_puuid("p2"));
        assert!(matches!(
            apply_snapshot(&mut other, &snapshot, false),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn platform_mapping_is_explicit() {
        assert_eq!(platform_id("BR").unwrap(), "BR1");
        assert_eq!(platform_id("euw").unwrap(), "EUW1");
        assert!(platform_id("XX").is_err());
    }
}
