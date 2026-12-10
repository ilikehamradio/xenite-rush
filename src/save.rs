//! Single-slot save game, stored as JSON in the user's data directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::entities::{Asteroid, Pickup, Player};
use crate::game::{Game, Mode, Station};
use crate::rival::Rival;

/// Bump when the save layout changes incompatibly.
const SAVE_VERSION: u32 = 1;

#[derive(Serialize)]
struct SaveRef<'a> {
    version: u32,
    player: &'a Player,
    asteroids: &'a [Asteroid],
    pickups: &'a [Pickup],
    rivals: &'a [Rival],
    stations: &'a [Station],
    home: usize,
    time: f32,
    next_rival_id: u32,
    rival_respawns: &'a [f32],
}

#[derive(Deserialize)]
struct SaveData {
    version: u32,
    player: Player,
    asteroids: Vec<Asteroid>,
    pickups: Vec<Pickup>,
    rivals: Vec<Rival>,
    stations: Vec<Station>,
    home: usize,
    time: f32,
    next_rival_id: u32,
    rival_respawns: Vec<f32>,
}

/// `$XDG_DATA_HOME/xenite-rush/save.json`, falling back to `~/.local/share`;
/// on Windows, `%APPDATA%\xenite-rush\save.json`.
pub fn path() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    }
    .unwrap_or_else(|| PathBuf::from("."));
    let path = base.join("xenite-rush").join("save.json");
    // The game used to be called Ore Miner; carry an old save over to the new place.
    let old = base.join("ore-miner").join("save.json");
    if !path.exists() && old.is_file() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::rename(&old, &path);
    }
    path
}

pub fn exists() -> bool {
    path().is_file()
}

impl Game {
    pub fn save(&self) -> Result<(), String> {
        let data = SaveRef {
            version: SAVE_VERSION,
            player: &self.player,
            asteroids: &self.asteroids,
            pickups: &self.pickups,
            rivals: &self.rivals,
            stations: &self.stations,
            home: self.home,
            time: self.time,
            next_rival_id: self.next_rival_id,
            rival_respawns: &self.rival_respawns,
        };
        let json = serde_json::to_string(&data).map_err(|e| e.to_string())?;
        let path = path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // Write then rename, so a crash mid-save can't leave a half-written file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn load(&mut self) -> Result<(), String> {
        let json = std::fs::read_to_string(path()).map_err(|e| e.to_string())?;
        let data: SaveData = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        if data.version != SAVE_VERSION {
            return Err(format!("save is version {}, this game reads version {SAVE_VERSION}", data.version));
        }
        if data.stations.is_empty() || data.home >= data.stations.len() {
            return Err("save has no valid stations".into());
        }
        self.player = data.player;
        self.player.invuln = 2.0;
        self.asteroids = data.asteroids;
        self.pickups = data.pickups;
        self.rivals = data.rivals;
        self.stations = data.stations;
        self.home = data.home;
        self.time = data.time;
        self.next_rival_id = data.next_rival_id;
        self.rival_respawns = data.rival_respawns;
        self.bullets.clear();
        self.particles.clear();
        self.messages.clear();
        self.mode = Mode::Flying;
        Ok(())
    }
}
