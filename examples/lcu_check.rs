use std::time::Duration;

use riftvault::lcu::lockfile::{league_lockfile, riot_lockfile, Lockfile};
use riftvault::lcu::{detect_league, detect_riot};

fn main() {
    for (name, path) in [("league", league_lockfile()), ("riot", riot_lockfile())] {
        match path {
            None => println!("{name}: lockfile ausente"),
            Some(p) => match Lockfile::read(&p) {
                Ok(l) => println!(
                    "{name}: process={} pid={} port={} alive={}",
                    l.process_name,
                    l.pid,
                    l.port,
                    l.is_alive()
                ),
                Err(e) => println!("{name}: erro ao ler lockfile: {e}"),
            },
        }
    }
    match detect_riot(Duration::from_secs(3)) {
        Ok((_, c)) => println!(
            "riot ready: {}",
            c.get::<serde_json::Value>("/riotclient/region-locale")
                .is_ok()
        ),
        Err(e) => println!("riot detect: {e}"),
    }
    match detect_league(Duration::from_secs(1)) {
        Ok((_, c)) => println!(
            "league ready: {}",
            c.get::<serde_json::Value>("/riotclient/region-locale")
                .is_ok()
        ),
        Err(e) => println!("league detect: {e}"),
    }
}
