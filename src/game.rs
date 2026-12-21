use std::collections::VecDeque;
use std::f32::consts::TAU;

use macroquad::prelude::*;
use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::contracts::{self, Contract, Job};
use crate::entities::*;
use crate::hud;
use crate::rival::{NAMES, PIRATE_START, Rival, RivalMode, ShipInfo, Surroundings};
use crate::save;
use crate::shop::{Gear, MenuItem, StationTab, Upgrade, HullClass, MAX_LEVEL};
use crate::sprites::{MINER_NOZZLES, SHIP_SCALE, STATION_REACH, STATION_SCALE, Sprites};
use crate::starfield::Starfield;

pub const WORLD_HALF: f32 = 20000.0;
/// Outer reach of a station's arms.
pub const STATION_RADIUS: f32 = STATION_REACH * STATION_SCALE;
/// The dashed ring around a station. Inside it you can dock, nothing can hurt you,
/// and the station's pull (see `station_pull`) draws you in.
pub const DOCK_RANGE: f32 = 300.0;
/// Where a coasting ship comes to rest: just outside the station's arms.
const PARK_RADIUS: f32 = STATION_RADIUS + 30.0;
/// Orbit speed the pull steers toward at the edge of the field; it falls to zero at PARK_RADIUS.
const ORBIT_SPEED: f32 = 160.0;
/// How fast (per unit of distance) the spiral closes in toward PARK_RADIUS.
const INWARD_RATE: f32 = 1.0;
/// How hard the field steers a coasting ship, at its strongest near the hub.
const PULL_STRENGTH: f32 = 4.0;
/// Rocks are nudged away from stations so approaches stay clear.
const STATION_CLEARANCE: f32 = 650.0;
const STATION_COUNT: usize = 7;
/// Minimum distance between stations: a real trip, but reachable once the fuel tank is upgraded.
const STATION_SPACING: f32 = 10000.0;
const STATION_NAMES: [&str; STATION_COUNT] =
    ["Haven", "Cinder Point", "Meridian", "Far Reach", "Kepler Yard", "Lantern", "Outpost Nine"];

/// Rocks per million square units of space. 4.0 is roughly 8 rocks on a 1080p screen.
const ASTEROID_DENSITY: f32 = 4.0;
/// World-wide rock count that meets ASTEROID_DENSITY.
const ASTEROID_TARGET: usize = (ASTEROID_DENSITY * (2.0 * WORLD_HALF) * (2.0 * WORLD_HALF) / 1.0e6) as usize;
/// The neighborhood around the player that is kept topped up to density, so
/// mined-out areas refill (just out of sight) instead of staying bare.
const LOCAL_ROCK_RANGE: f32 = 2500.0;
/// Fraction of full density the neighborhood may drop to before refilling.
/// Below 1 so the station clear zones, which never get rocks, don't count against it.
const LOCAL_ROCK_FLOOR: f32 = 0.7;
/// Beyond this distance from the player things are well out of sight, so the
/// world can tidy them up.
const FAR_AWAY: f32 = 4000.0;
/// Momentum a shot carries per point of damage; a hit changes the target's
/// velocity by this times the damage, divided by the target's mass.
const IMPULSE_PER_DAMAGE: f32 = 1.5;
const PLAYER_MASS: f32 = 1.0;
const RIVAL_MASS: f32 = 1.2;
/// How springy ship-on-ship bumps are: 0 just stops them, 1 is a full bounce.
const SHIP_BOUNCE: f32 = 0.4;
/// Ship-on-ship knocks slower than this are just scraping and do no damage.
const BUMP_MIN_SPEED: f32 = 20.0;
/// Damage from a ship knock: a flat amount plus more per unit of closing speed,
/// split between the ships by mass (see `collide_ships`).
const BUMP_DAMAGE: f32 = 3.0;
const BUMP_DAMAGE_PER_SPEED: f32 = 0.06;
/// Base chance a bumped rival turns on whoever hit it; harder knocks raise it.
const BUMP_ANGER_CHANCE: f32 = 0.25;
/// Rocks closing faster than this smash each other; slower bumps bounce.
const ROCK_BREAK_SPEED: f32 = 10.0;
/// Rocks faster than this (e.g. flung fragments) slowly settle back to a drift.
const ROCK_CRUISE_SPEED: f32 = 15.0;
const RIVAL_COUNT: usize = 16;
/// The world is far too big for the rivals to cross paths with you by chance, so
/// the game keeps a presence nearby: this many rivals within LOCAL_RANGE near the
/// stations, more out in dangerous space.
const RIVALS_NEARBY: usize = 2;
const RIVALS_NEARBY_DEEP: usize = 5;
const LOCAL_RANGE: f32 = 3000.0;
/// How often (seconds) to check, and top up by moving one distant rival closer.
const RIVAL_CHECK_SECS: f32 = 8.0;
/// How close a piece of ore must get to a rival to be taken in (about the size of their hulls).
const RIVAL_PICKUP_RADIUS: f32 = 26.0;
const RIVAL_RESPAWN_SECS: f32 = 45.0;
const RIVAL_BOUNTY: u32 = 150;
/// How many of the rivals are pirates; the rest are miners.
const PIRATE_COUNT: usize = 5;
/// Distance from the nearest station at which space is as dangerous as it gets.
const DEEP_SPACE: f32 = 8000.0;
/// Warlords only turn up where danger is at least this high.
const WARLORD_DANGER: f32 = 0.6;
/// Chance per rival check (every RIVAL_CHECK_SECS) of a warlord showing up.
const WARLORD_CHANCE: f32 = 0.12;
/// Quiet time after a warlord falls before another can appear.
const WARLORD_COOLDOWN: f32 = 240.0;
const MISSILE_SPEED: f32 = 480.0;
const MISSILE_DAMAGE: f32 = 90.0;
const MISSILE_COOLDOWN: f32 = 1.8;
/// How sharply (radians/second) a missile can turn toward its target.
const MISSILE_TURN: f32 = 4.0;
/// Missiles only lock onto ships this close.
const MISSILE_LOCK_RANGE: f32 = 1200.0;
/// Afterburner multiplies thrust and top speed by these, and fuel burn by four.
const BOOST_THRUST: f32 = 2.2;
const BOOST_SPEED: f32 = 1.5;
const SHIELD_RECHARGE: f32 = 20.0;
/// Pirate scanner range.
const SCAN_RANGE: f32 = 1600.0;
/// A refinery adds this share to everything sold.
const REFINERY_BONUS: f32 = 0.25;
/// Engine fuel use per second of full thrust.
const FUEL_BURN: f32 = 2.4;
const PLAYER_BULLET_SPEED: f32 = 700.0;
const FUEL_PRICE: f32 = 0.5;
const REPAIR_PRICE: f32 = 1.0;
/// Sounds farther than this from the player are silent.
const HEARING_RANGE: f32 = 1400.0;
/// Frames of timing history kept for the FPS graph.
const FRAME_HISTORY: usize = 120;

#[derive(Serialize, Deserialize)]
pub struct Station {
    pub name: String,
    pub pos: Vec2,
    #[serde(default)]
    pub offers: Vec<Contract>,
}

pub fn nearest_station_index(stations: &[Station], pos: Vec2) -> usize {
    (0..stations.len())
        .min_by(|&a, &b| {
            stations[a].pos.distance_squared(pos).total_cmp(&stations[b].pos.distance_squared(pos))
        })
        .expect("the world always has stations")
}

pub fn nearest_station(stations: &[Station], pos: Vec2) -> &Station {
    &stations[nearest_station_index(stations, pos)]
}

/// A station's pull. Inside the docking ring a coasting ship is gradually slowed and
/// swung into a spiral that parks it at PARK_RADIUS, inside docking range. The
/// spiral turns whichever way the ship is already moving around the station; a
/// head-on approach just sinks straight in. The pull ramps up from nothing at the
/// edge, and thrusting weakens it a lot, so a ship under power can always break away.
pub fn station_pull(pos: Vec2, vel: Vec2, station: Vec2, thrusting: bool, dt: f32) -> Vec2 {
    let offset = pos - station;
    let r = offset.length();
    if !(1.0..DOCK_RANGE).contains(&r) {
        return vel;
    }
    let out = offset / r;
    // Clockwise on screen, since world y points down.
    let clockwise = vec2(-out.y, out.x);
    // +1 circling clockwise, -1 counter-clockwise, in between for mostly radial motion.
    let turn = (vel.dot(clockwise) / 60.0).clamp(-1.0, 1.0);
    // 1 at the edge of the field, 0 at the parking radius.
    let reach = ((r - PARK_RADIUS) / (DOCK_RANGE - PARK_RADIUS)).clamp(0.0, 1.0);
    let inward = ((r - PARK_RADIUS) * INWARD_RATE).clamp(-60.0, 90.0);
    let target = clockwise * turn * ORBIT_SPEED * reach - out * inward;

    let mut strength = PULL_STRENGTH * (1.0 - reach).sqrt();
    if thrusting {
        strength *= 0.2;
    }
    vel + (target - vel) * (strength * dt).min(1.0)
}

/// How dangerous a spot is, 0 (by a station) to 1 (deep space): it sets how
/// rich the rocks are and how many, and how tough, the ships out there are.
pub fn danger_at(stations: &[Station], pos: Vec2) -> f32 {
    let d = pos.distance(nearest_station(stations, pos).pos);
    ((d - DOCK_RANGE * 3.0) / (DEEP_SPACE - DOCK_RANGE * 3.0)).clamp(0.0, 1.0)
}

/// Name and color of the zone at a given danger level.
pub fn zone(danger: f32) -> (&'static str, Color) {
    if danger < 0.2 {
        ("Patrolled space", Color::new(0.45, 0.9, 0.55, 1.0))
    } else if danger < 0.45 {
        ("Frontier", Color::new(0.9, 0.9, 0.4, 1.0))
    } else if danger < 0.7 {
        ("Wilds", Color::new(1.0, 0.6, 0.25, 1.0))
    } else {
        ("Deep black", Color::new(1.0, 0.3, 0.3, 1.0))
    }
}

/// Rival level for a spot: tougher further out, with some spread either way.
fn tier_for(danger: f32) -> u8 {
    (danger * MAX_LEVEL as f32 + gen_range(-1.5, 1.5)).round().clamp(0.0, MAX_LEVEL as f32) as u8
}

#[derive(Clone, Copy)]
pub enum Mode {
    Flying,
    Docked { station: usize, tab: usize, selected: usize },
    Dead { timer: f32 },
}

/// Full-screen menus that freeze the game while open.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Title,
    Pause,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Continue,
    NewGame,
    Resume,
    Save,
    Load,
    ToggleSound,
    Quit,
}

pub struct Message {
    pub text: String,
    pub time: f32,
}

impl Message {
    fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), time: 4.0 }
    }
}

pub struct Game {
    pub player: Player,
    pub asteroids: Vec<Asteroid>,
    pub pickups: Vec<Pickup>,
    pub bullets: Vec<Bullet>,
    pub particles: Vec<Particle>,
    pub rivals: Vec<Rival>,
    pub stations: Vec<Station>,
    /// Station you last docked at; you respawn there.
    pub home: usize,
    pub mode: Mode,
    /// Open menu, if any, and its highlighted row.
    pub overlay: Option<(Overlay, usize)>,
    pub messages: Vec<Message>,
    pub time: f32,
    pub show_map: bool,
    pub muted: bool,
    pub quit: bool,
    /// Sounds triggered this frame with their volumes; main plays and clears them.
    pub sounds: Vec<(Sfx, f32)>,
    /// Recent real frame durations in seconds, newest last, for the FPS readout.
    pub frame_times: VecDeque<f32>,
    /// Milliseconds the game itself spent on the last frame (update + draw), set by main.
    pub cpu_ms: f32,
    pub(crate) next_rival_id: u32,
    pub(crate) rival_respawns: Vec<f32>,
    starfield: Starfield,
    asteroid_timer: f32,
    rival_check: f32,
    /// Seconds until a warlord may appear again.
    warlord_cooldown: f32,
    confirm_new_game: bool,
}

fn key_any(keys: &[KeyCode]) -> bool {
    keys.iter().any(|&k| is_key_down(k))
}

fn pressed_any(keys: &[KeyCode]) -> bool {
    keys.iter().any(|&k| is_key_pressed(k))
}

fn random_point(margin: f32) -> Vec2 {
    let m = WORLD_HALF - margin;
    vec2(gen_range(-m, m), gen_range(-m, m))
}

/// Volume for a sound at `pos` heard from `listener`, or None if it's out of earshot.
fn audible(listener: Vec2, pos: Vec2, volume: f32) -> Option<f32> {
    let v = volume * (1.0 - listener.distance(pos) / HEARING_RANGE);
    (v > 0.02).then_some(v)
}

fn generate_stations() -> Vec<Station> {
    let mut spacing = STATION_SPACING;
    loop {
        // The first sits at the center so a new game starts in the middle of things.
        let mut points = vec![Vec2::ZERO];
        for _ in 0..5000 {
            if points.len() == STATION_COUNT {
                break;
            }
            let p = random_point(2500.0);
            if points.iter().all(|q| q.distance(p) >= spacing) {
                points.push(p);
            }
        }
        if points.len() == STATION_COUNT {
            return STATION_NAMES
                .iter()
                .zip(points)
                .map(|(name, pos)| Station { name: name.to_string(), pos, offers: Vec::new() })
                .collect();
        }
        spacing *= 0.95;
    }
}

impl Game {
    /// A fresh world with the title menu open.
    pub fn new() -> Self {
        let mut game = Self::fresh();
        game.overlay = Some((Overlay::Title, 0));
        game
    }

    fn fresh() -> Self {
        let stations = generate_stations();
        let player = Player::new(stations[0].pos + vec2(0.0, PARK_RADIUS));
        let mut game = Self {
            player,
            asteroids: Vec::new(),
            pickups: Vec::new(),
            bullets: Vec::new(),
            particles: Vec::new(),
            rivals: Vec::new(),
            stations,
            home: 0,
            mode: Mode::Flying,
            overlay: None,
            messages: Vec::new(),
            time: 0.0,
            show_map: false,
            muted: false,
            quit: false,
            sounds: Vec::new(),
            frame_times: VecDeque::new(),
            cpu_ms: 0.0,
            next_rival_id: 0,
            rival_respawns: Vec::new(),
            starfield: Starfield::new(),
            asteroid_timer: 0.0,
            rival_check: RIVAL_CHECK_SECS,
            warlord_cooldown: WARLORD_COOLDOWN / 2.0,
            confirm_new_game: false,
        };
        for _ in 0..ASTEROID_TARGET {
            game.spawn_asteroid(None);
        }
        for i in 0..RIVAL_COUNT {
            game.spawn_rival(i < PIRATE_COUNT);
        }
        game.message("Shoot rocks, scoop up the ore, and sell it at a station.");
        game.message("Rocks far from stations are richer, but so are the pirates. TAB shows the map.");
        game
    }

    fn message(&mut self, text: impl Into<String>) {
        self.messages.push(Message::new(text));
    }

    fn sound(&mut self, sfx: Sfx, volume: f32) {
        self.sounds.push((sfx, volume));
    }

    fn sound_at(&mut self, sfx: Sfx, pos: Vec2, volume: f32) {
        if let Some(v) = audible(self.player.pos, pos, volume) {
            self.sounds.push((sfx, v));
        }
    }

    pub fn in_dock_range(&self, pos: Vec2) -> bool {
        self.stations.iter().any(|s| s.pos.distance(pos) < DOCK_RANGE)
    }

    /// Places a rock somewhere in the world, at least `avoid`'s radius from its center.
    fn spawn_asteroid(&mut self, avoid: Option<(Vec2, f32)>) {
        loop {
            let p = random_point(100.0);
            if !avoid.is_some_and(|(c, r)| p.distance(c) < r) && self.try_place_asteroid(p) {
                return;
            }
        }
    }

    /// Places a rock near the player but just out of sight; may give up near stations.
    fn spawn_asteroid_nearby(&mut self) {
        let me = self.player.pos;
        let view = vec2(screen_width(), screen_height()).length() * 0.5 + 150.0;
        for _ in 0..20 {
            let p = me + dir(gen_range(0.0, TAU)) * gen_range(view.min(LOCAL_ROCK_RANGE - 100.0), LOCAL_ROCK_RANGE);
            let m = WORLD_HALF - 100.0;
            if p.x.abs() < m && p.y.abs() < m && self.try_place_asteroid(p) {
                return;
            }
        }
    }

    /// Adds a rock at `p` unless that's too close to a station or another rock.
    fn try_place_asteroid(&mut self, p: Vec2) -> bool {
        let radius = gen_range(22.0, 85.0);
        let near_station = self.stations.iter().any(|s| s.pos.distance(p) < STATION_CLEARANCE + 300.0);
        let clear = radius + 40.0;
        let on_ship = self.player.pos.distance(p) < clear + Player::HIT_RADIUS
            || self.rivals.iter().any(|r| r.pos.distance(p) < clear + r.body_radius());
        if near_station || on_ship || self.asteroids.iter().any(|a| a.pos.distance(p) < a.radius + radius + 20.0) {
            return false;
        }
        let depth = danger_at(&self.stations, p);
        let vel = dir(gen_range(0.0, TAU)) * gen_range(2.0, 12.0);
        self.asteroids.push(Asteroid::new(p, radius, vel, Asteroid::roll_composition(depth)));
        true
    }

    fn spawn_rival(&mut self, pirate: bool) {
        let names = if pirate { PIRATE_START..NAMES.len() } else { 0..PIRATE_START };
        let first = names.start;
        let name_index = names.into_iter().find(|&i| !self.rivals.iter().any(|r| r.name_index == i)).unwrap_or(first);
        let pos = loop {
            let p = random_point(500.0);
            let near_station = self.stations.iter().any(|s| s.pos.distance(p) < STATION_CLEARANCE);
            if p.distance(self.player.pos) > 1500.0 && !near_station {
                break p;
            }
        };
        let tier = tier_for(danger_at(&self.stations, pos));
        self.rivals.push(Rival::new(self.next_rival_id, name_index, pos, tier, false));
        self.next_rival_id += 1;
    }

    /// A warlord appears just out of sight, preferably ahead of the player.
    fn spawn_warlord(&mut self) {
        let used: Vec<usize> = self.rivals.iter().map(|r| r.name_index).collect();
        let name_index = (PIRATE_START..NAMES.len()).find(|i| !used.contains(i)).unwrap_or(PIRATE_START);
        let view = vec2(screen_width(), screen_height()).length() * 0.5;
        let pos = self.player.pos + dir(gen_range(0.0, TAU)) * (view + 400.0);
        let warlord = Rival::new(self.next_rival_id, name_index, pos, MAX_LEVEL, true);
        self.next_rival_id += 1;
        self.message(format!("{} has been sighted nearby. Big bounty, bigger guns.", warlord.title()));
        self.sound(Sfx::Alert, 0.9);
        self.rivals.push(warlord);
    }

    pub fn danger(&self) -> f32 {
        danger_at(&self.stations, self.player.pos)
    }

    pub fn station_names(&self) -> impl Fn(usize) -> String + '_ {
        |i| self.stations.get(i).map_or_else(|| "?".into(), |s| s.name.clone())
    }

    /// Whether the player's scanner has unmasked this rival.
    pub fn scanned(&self, r: &Rival) -> bool {
        self.player.upgrades.has(Gear::Scanner) && r.pos.distance(self.player.pos) < SCAN_RANGE
    }

    /// What selling the hold fetches right now, refinery included.
    pub fn sale_value(&self) -> u32 {
        let value = cargo_value(&self.player.cargo);
        if self.player.upgrades.has(Gear::Refinery) { (value as f32 * (1.0 + REFINERY_BONUS)) as u32 } else { value }
    }

    pub fn refuel_cost(&self) -> u32 {
        ((self.player.upgrades.max_fuel() - self.player.fuel) * FUEL_PRICE).ceil() as u32
    }

    pub fn repair_cost(&self) -> u32 {
        ((self.player.upgrades.max_hull() - self.player.hull) * REPAIR_PRICE).ceil() as u32
    }

    pub fn tow_cost(&self) -> u32 {
        let dist = self.player.pos.distance(nearest_station(&self.stations, self.player.pos).pos);
        40 + (dist / 25.0) as u32
    }

    pub fn update(&mut self, dt: f32) {
        self.frame_times.push_back(get_frame_time());
        if self.frame_times.len() > FRAME_HISTORY {
            self.frame_times.pop_front();
        }
        if let Some((overlay, selected)) = self.overlay {
            self.update_overlay(overlay, selected);
            return;
        }
        let docked = matches!(self.mode, Mode::Docked { .. });
        if is_key_pressed(KeyCode::P) || (!docked && is_key_pressed(KeyCode::Escape)) {
            self.overlay = Some((Overlay::Pause, 0));
            return;
        }
        if is_key_pressed(KeyCode::Tab) {
            self.show_map = !self.show_map;
        }
        if is_key_pressed(KeyCode::M) {
            self.muted = !self.muted;
        }
        self.time += dt;

        match self.mode {
            Mode::Flying => self.update_player(dt),
            Mode::Docked { station, tab, selected } => self.update_station_menu(station, tab, selected),
            Mode::Dead { timer } => {
                if timer <= dt {
                    self.respawn_player();
                } else {
                    self.mode = Mode::Dead { timer: timer - dt };
                }
            }
        }

        self.update_world(dt);
        self.update_rivals(dt);
        self.update_bullets(dt);
        self.collide_asteroids();
        self.collide_ships();
        self.collide_player();
        self.messages.retain_mut(|m| {
            m.time -= dt;
            m.time > 0.0
        });
    }

    pub fn overlay_items(&self, overlay: Overlay) -> Vec<(MenuAction, String)> {
        let sound = if self.muted { "Sound: off" } else { "Sound: on" };
        let has_save = save::exists();
        let mut items = Vec::new();
        match overlay {
            Overlay::Title => {
                if has_save {
                    items.push((MenuAction::Continue, "Continue saved game".into()));
                }
                items.push((MenuAction::NewGame, "New game".into()));
            }
            Overlay::Pause => {
                items.push((MenuAction::Resume, "Resume".into()));
                items.push((MenuAction::Save, "Save game".into()));
                if has_save {
                    items.push((MenuAction::Load, "Load saved game".into()));
                }
                let new_game = if self.confirm_new_game { "New game: press again to confirm" } else { "New game" };
                items.push((MenuAction::NewGame, new_game.into()));
            }
        }
        items.push((MenuAction::ToggleSound, sound.into()));
        items.push((MenuAction::Quit, "Quit".into()));
        items
    }

    fn update_overlay(&mut self, overlay: Overlay, mut selected: usize) {
        let items = self.overlay_items(overlay);
        selected = selected.min(items.len() - 1);
        if pressed_any(&[KeyCode::W, KeyCode::Up]) {
            selected = (selected + items.len() - 1) % items.len();
            self.confirm_new_game = false;
            self.sound(Sfx::Click, 0.6);
        }
        if pressed_any(&[KeyCode::S, KeyCode::Down]) {
            selected = (selected + 1) % items.len();
            self.confirm_new_game = false;
            self.sound(Sfx::Click, 0.6);
        }
        if overlay == Overlay::Pause && pressed_any(&[KeyCode::Escape, KeyCode::P]) {
            self.overlay = None;
            self.confirm_new_game = false;
            return;
        }
        self.overlay = Some((overlay, selected));
        if pressed_any(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]) {
            self.run_action(overlay, items[selected].0);
        }
    }

    fn run_action(&mut self, overlay: Overlay, action: MenuAction) {
        match action {
            MenuAction::Continue | MenuAction::Load => match self.load() {
                Ok(()) => {
                    self.overlay = None;
                    self.message("Game loaded.");
                    self.sound(Sfx::Dock, 0.8);
                }
                Err(e) => {
                    self.message(format!("Couldn't load the saved game: {e}"));
                    self.sound(Sfx::Deny, 0.8);
                }
            },
            MenuAction::NewGame => {
                // Abandoning a game in progress takes a second press.
                if overlay == Overlay::Pause && !self.confirm_new_game {
                    self.confirm_new_game = true;
                    self.sound(Sfx::Deny, 0.6);
                    return;
                }
                let (muted, frame_times) = (self.muted, std::mem::take(&mut self.frame_times));
                *self = Self::fresh();
                self.muted = muted;
                self.frame_times = frame_times;
            }
            MenuAction::Resume => self.overlay = None,
            MenuAction::Save => match self.save() {
                Ok(()) => {
                    self.overlay = None;
                    self.message(format!("Game saved to {}", save::path().display()));
                    self.sound(Sfx::Cash, 0.8);
                }
                Err(e) => {
                    self.message(format!("Couldn't save: {e}"));
                    self.sound(Sfx::Deny, 0.8);
                }
            },
            MenuAction::ToggleSound => {
                self.muted = !self.muted;
                self.sound(Sfx::Click, 0.6);
            }
            MenuAction::Quit => self.quit = true,
        }
    }

    fn update_player(&mut self, dt: f32) {
        // Weapons are locked out inside a station's docking ring.
        let weapons_safe = self.in_dock_range(self.player.pos);
        if weapons_safe && is_key_pressed(KeyCode::Space) {
            self.sound(Sfx::Deny, 0.5);
        }
        let p = &mut self.player;
        let turn = p.upgrades.turn_rate();
        if key_any(&[KeyCode::A, KeyCode::Left]) {
            p.angle -= turn * dt;
        }
        if key_any(&[KeyCode::D, KeyCode::Right]) {
            p.angle += turn * dt;
        }

        let forward = dir(p.angle);
        let side = vec2(-forward.y, forward.x);
        p.boosting = p.upgrades.has(Gear::Afterburner)
            && key_any(&[KeyCode::LeftShift, KeyCode::RightShift])
            && key_any(&[KeyCode::W, KeyCode::Up])
            && p.fuel > 0.0;
        let (boost_thrust, boost_burn) = if p.boosting { (BOOST_THRUST, 4.0) } else { (1.0, 1.0) };
        let thrust = p.upgrades.thrust() * boost_thrust;
        p.thrusting = false;
        if p.fuel > 0.0 {
            if key_any(&[KeyCode::W, KeyCode::Up]) {
                p.vel += forward * thrust * dt;
                p.fuel -= FUEL_BURN * boost_burn * dt;
                p.thrusting = true;
            } else if key_any(&[KeyCode::S, KeyCode::Down]) {
                p.vel -= forward * thrust * 0.5 * dt;
                p.fuel -= FUEL_BURN * 0.5 * dt;
            }
            p.fuel = p.fuel.max(0.0);
        }
        let station = nearest_station(&self.stations, p.pos).pos;
        p.vel = station_pull(p.pos, p.vel, station, p.thrusting, dt);
        // A little drag keeps the ship controllable; low enough that coasting covers real distance.
        p.vel *= 1.0 - 0.15 * dt;
        let top_speed = p.upgrades.max_speed() * if p.boosting { BOOST_SPEED } else { 1.0 };
        // Past top speed (say, just after a boost) the ship eases back down rather than snapping.
        let speed = p.vel.length();
        if speed > top_speed {
            p.vel *= (top_speed.max(speed - 300.0 * dt)) / speed;
        }
        p.pos += p.vel * dt;
        bounce(&mut p.pos, &mut p.vel);
        p.invuln = (p.invuln - dt).max(0.0);

        let max_shield = p.upgrades.max_shield();
        p.shield_delay -= dt;
        if p.shield_delay <= 0.0 {
            p.shield = (p.shield + SHIELD_RECHARGE * dt).min(max_shield);
        }
        p.shield = p.shield.min(max_shield);

        p.fire_cooldown -= dt;
        if is_key_down(KeyCode::Space) && p.fire_cooldown <= 0.0 && !weapons_safe {
            p.fire_cooldown = p.upgrades.fire_interval();
            let recoil = p.upgrades.recoil();
            for &(offset, spread) in p.upgrades.barrel_layout() {
                let aim = dir(p.angle + spread);
                // Powerful shots push back; sustained fire adds up to real momentum.
                p.vel -= aim * recoil;
                self.bullets.push(Bullet {
                    pos: p.pos + forward * 21.0 + side * offset,
                    vel: aim * PLAYER_BULLET_SPEED + p.vel,
                    life: 0.9,
                    damage: p.upgrades.laser_damage(),
                    owner: Owner::Player,
                    seeking: false,
                });
            }
            self.sounds.push((Sfx::Laser, 0.5));
        }
        p.missile_cooldown -= dt;
        if p.upgrades.has(Gear::Missiles) && is_key_pressed(KeyCode::F) && !weapons_safe {
            if p.missile_cooldown <= 0.0 {
                p.missile_cooldown = MISSILE_COOLDOWN;
                self.bullets.push(Bullet {
                    pos: p.pos + forward * 18.0,
                    vel: forward * MISSILE_SPEED + p.vel * 0.5,
                    life: 4.0,
                    damage: MISSILE_DAMAGE,
                    owner: Owner::Player,
                    seeking: true,
                });
                self.sounds.push((Sfx::Laser, 0.8));
            } else {
                self.sounds.push((Sfx::Deny, 0.4));
            }
        }
        if p.thrusting {
            // Faint sparks streaming from the nozzles.
            for &nozzle in &MINER_NOZZLES {
                if gen_range(0.0, 1.0) < 0.3 {
                    let at = p.pos + (forward * nozzle.x + side * nozzle.y) * SHIP_SCALE;
                    let jitter = vec2(gen_range(-15.0, 15.0), gen_range(-15.0, 15.0));
                    let vel = p.vel - forward * gen_range(140.0, 220.0) + jitter;
                    self.particles.push(Particle::new(at, vel, 0.3, 1.2, Color::new(1.0, 0.7, 0.35, 0.6)));
                }
            }
        }

        let near = nearest_station_index(&self.stations, self.player.pos);
        if is_key_pressed(KeyCode::E) && self.player.pos.distance(self.stations[near].pos) < DOCK_RANGE {
            self.player.vel = Vec2::ZERO;
            self.home = near;
            self.mode = Mode::Docked { station: near, tab: 0, selected: 0 };
            self.sound(Sfx::Dock, 0.8);
            self.on_dock(near);
        }
        if is_key_pressed(KeyCode::T) && self.player.fuel <= 0.0 {
            self.call_tow();
        }
    }

    /// Rows of a station menu tab, in display order.
    pub fn menu_items(&self, station: usize, tab: StationTab) -> Vec<MenuItem> {
        let mut items = match tab {
            StationTab::Services => vec![MenuItem::Sell, MenuItem::Refuel, MenuItem::Repair],
            StationTab::Upgrades => {
                use Upgrade::*;
                [Laser, FireRate, Barrels, Engine, CargoHold, FuelTank, Armor, Magnet].map(MenuItem::Buy).to_vec()
            }
            StationTab::Shipyard => HullClass::ALL
                .map(MenuItem::BuyHull)
                .into_iter()
                .chain(Gear::ALL.map(MenuItem::BuyGear))
                .collect(),
            StationTab::Contracts => (0..self.stations[station].offers.len())
                .map(MenuItem::TakeContract)
                .chain((0..self.player.contracts.len()).map(MenuItem::Abandon))
                .collect(),
        };
        items.push(MenuItem::Undock);
        items
    }

    fn update_station_menu(&mut self, station: usize, mut tab: usize, mut selected: usize) {
        let tabs = StationTab::ALL.len();
        if pressed_any(&[KeyCode::A, KeyCode::Left, KeyCode::Q]) {
            tab = (tab + tabs - 1) % tabs;
            selected = 0;
            self.sound(Sfx::Click, 0.6);
        }
        if pressed_any(&[KeyCode::D, KeyCode::Right]) {
            tab = (tab + 1) % tabs;
            selected = 0;
            self.sound(Sfx::Click, 0.6);
        }
        let items = self.menu_items(station, StationTab::ALL[tab]);
        selected = selected.min(items.len() - 1);
        if pressed_any(&[KeyCode::W, KeyCode::Up]) {
            selected = (selected + items.len() - 1) % items.len();
            self.sound(Sfx::Click, 0.6);
        }
        if pressed_any(&[KeyCode::S, KeyCode::Down]) {
            selected = (selected + 1) % items.len();
            self.sound(Sfx::Click, 0.6);
        }
        let mut undock = pressed_any(&[KeyCode::Escape, KeyCode::E]);
        if pressed_any(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]) {
            match items[selected] {
                MenuItem::Undock => undock = true,
                item => self.activate(station, item),
            }
        }
        self.mode = if undock {
            self.player.invuln = 1.0;
            Mode::Flying
        } else {
            Mode::Docked { station, tab, selected }
        };
    }

    fn activate(&mut self, station: usize, item: MenuItem) {
        let p = &mut self.player;
        match item {
            MenuItem::Sell => {
                let value = self.sale_value();
                let p = &mut self.player;
                if value == 0 {
                    self.message("Your hold is empty.");
                    self.sound(Sfx::Deny, 0.7);
                } else {
                    p.credits += value;
                    p.cargo = [0; ORE_COUNT];
                    self.message(format!("Sold cargo for ${value}."));
                    self.sound(Sfx::Cash, 0.8);
                }
            }
            MenuItem::Refuel => {
                let cost = self.refuel_cost();
                let p = &mut self.player;
                if cost == 0 || p.credits == 0 {
                    let text = if cost == 0 { "Tank is already full." } else { "You can't afford any fuel." };
                    self.message(text);
                    self.sound(Sfx::Deny, 0.7);
                } else if p.credits >= cost {
                    p.credits -= cost;
                    p.fuel = p.upgrades.max_fuel();
                    self.sound(Sfx::Click, 0.8);
                } else {
                    p.fuel += p.credits as f32 / FUEL_PRICE;
                    p.credits = 0;
                    self.message("Bought as much fuel as you could afford.");
                    self.sound(Sfx::Click, 0.8);
                }
            }
            MenuItem::Repair => {
                let cost = self.repair_cost();
                let p = &mut self.player;
                if cost == 0 || p.credits == 0 {
                    let text = if cost == 0 { "Hull is in perfect shape." } else { "You can't afford repairs." };
                    self.message(text);
                    self.sound(Sfx::Deny, 0.7);
                } else if p.credits >= cost {
                    p.credits -= cost;
                    p.hull = p.upgrades.max_hull();
                    self.sound(Sfx::Click, 0.8);
                } else {
                    p.hull += p.credits as f32 / REPAIR_PRICE;
                    p.credits = 0;
                    self.message("Patched up what you could afford.");
                    self.sound(Sfx::Click, 0.8);
                }
            }
            MenuItem::Buy(u) => match p.upgrades.cost(u) {
                None => {
                    self.message(format!("{} is fully upgraded.", u.name()));
                    self.sound(Sfx::Deny, 0.7);
                }
                Some(cost) if cost > p.credits => {
                    let text = format!("Need ${} more for {}.", cost - p.credits, u.name());
                    self.message(text);
                    self.sound(Sfx::Deny, 0.7);
                }
                Some(cost) => {
                    p.credits -= cost;
                    let (old_fuel, old_hull) = (p.upgrades.max_fuel(), p.upgrades.max_hull());
                    p.upgrades.raise(u);
                    // Bigger tanks and armor come filled.
                    p.fuel += p.upgrades.max_fuel() - old_fuel;
                    p.hull += p.upgrades.max_hull() - old_hull;
                    let level = p.upgrades.level(u);
                    self.message(format!("{} upgraded to level {level}.", u.name()));
                    self.sound(Sfx::Upgrade, 0.8);
                }
            },
            MenuItem::BuyHull(h) => {
                if p.upgrades.hull == h {
                    self.message(format!("You're already flying a {}.", h.name()));
                    self.sound(Sfx::Deny, 0.7);
                } else if self.try_pay(h.price()) {
                    let p = &mut self.player;
                    let (hull_share, fuel_share) = (p.hull / p.upgrades.max_hull(), p.fuel / p.upgrades.max_fuel());
                    p.upgrades.hull = h;
                    p.hull = p.upgrades.max_hull() * hull_share;
                    p.fuel = p.upgrades.max_fuel() * fuel_share;
                    // A smaller hold can't take what the old one carried; the dock buys the overflow.
                    let mut spill = cargo_total(&p.cargo).saturating_sub(p.upgrades.cargo_capacity());
                    let mut refund = 0;
                    for ore in Ore::ALL {
                        let n = p.cargo[ore as usize].min(spill);
                        p.cargo[ore as usize] -= n;
                        spill -= n;
                        refund += n * ore.price();
                    }
                    p.credits += refund;
                    self.message(format!("Your upgrades were moved into a new {} hull.", h.name()));
                    self.sound(Sfx::Upgrade, 0.8);
                }
            }
            MenuItem::BuyGear(g) => {
                if p.upgrades.has(g) {
                    self.message(format!("{} is already fitted.", g.name()));
                    self.sound(Sfx::Deny, 0.7);
                } else if self.try_pay(g.price()) {
                    self.player.upgrades.gear.push(g);
                    self.message(format!("{} fitted.", g.name()));
                    self.sound(Sfx::Upgrade, 0.8);
                }
            }
            MenuItem::TakeContract(i) => self.take_contract(station, i),
            MenuItem::Abandon(i) => {
                if i < self.player.contracts.len() {
                    let c = self.player.contracts.remove(i);
                    let text = c.describe(self.station_names());
                    self.message(format!("Abandoned: {text}"));
                    self.sound(Sfx::Deny, 0.6);
                }
            }
            MenuItem::Undock => {}
        }
    }

    /// Takes (credits, parts) if the player has both, else explains what's missing.
    fn try_pay(&mut self, (credits, parts): (u32, u32)) -> bool {
        let p = &mut self.player;
        if p.credits < credits || p.parts < parts {
            let mut short = Vec::new();
            if p.credits < credits {
                short.push(format!("${}", credits - p.credits));
            }
            if p.parts < parts {
                short.push(format!("{} parts", parts - p.parts));
            }
            self.message(format!("Need {} more.", short.join(" and ")));
            self.sound(Sfx::Deny, 0.7);
            return false;
        }
        p.credits -= credits;
        p.parts -= parts;
        true
    }

    fn take_contract(&mut self, station: usize, i: usize) {
        if self.player.contracts.len() >= contracts::MAX_ACTIVE {
            self.message(format!("You can only hold {} contracts at once.", contracts::MAX_ACTIVE));
            self.sound(Sfx::Deny, 0.7);
            return;
        }
        let offers = &mut self.stations[station].offers;
        if i >= offers.len() {
            return;
        }
        let c = offers.remove(i);
        // A posted bounty tells everyone who the target is.
        if let Job::Bounty { target, .. } = c.job
            && let Some(r) = self.rivals.iter_mut().find(|r| r.id == target)
        {
            r.revealed = true;
        }
        let text = c.describe(self.station_names());
        self.player.contracts.push(c);
        self.message(format!("Contract taken: {text}"));
        self.sound(Sfx::Click, 0.8);
    }

    /// Hands in deliveries for this station and tops up its job board.
    fn on_dock(&mut self, station: usize) {
        let mut done = Vec::new();
        let p = &mut self.player;
        p.contracts.retain(|c| match c.job {
            Job::Deliver { ore, amount, to } if to == station && p.cargo[ore as usize] >= amount => {
                p.cargo[ore as usize] -= amount;
                done.push(c.clone());
                false
            }
            _ => true,
        });
        for c in done {
            self.complete(&c);
        }

        let positions: Vec<Vec2> = self.stations.iter().map(|s| s.pos).collect();
        let wanted: Vec<u32> = self
            .stations
            .iter()
            .flat_map(|s| &s.offers)
            .chain(&self.player.contracts)
            .filter_map(|c| match c.job {
                Job::Bounty { target, .. } => Some(target),
                _ => None,
            })
            .collect();
        let mut candidates: Vec<&Rival> = self.rivals.iter().filter(|r| r.pirate && !wanted.contains(&r.id)).collect();
        // Warlords go on the board first; otherwise any pirate might be wanted.
        candidates.sort_by_key(|r| !r.boss);
        let mut bounties = candidates.into_iter();
        let offers = &mut self.stations[station].offers;
        while offers.len() < contracts::OFFERS_PER_STATION {
            let pick_bounty = gen_range(0.0, 1.0) < 0.4 || offers.iter().all(|c| matches!(c.job, Job::Deliver { .. })) && offers.len() == 2;
            let next = if pick_bounty { bounties.next().map(contracts::bounty) } else { None };
            offers.push(next.unwrap_or_else(|| contracts::delivery(station, &positions)));
        }
    }

    fn complete(&mut self, c: &Contract) {
        let p = &mut self.player;
        p.credits += c.reward;
        p.parts += c.parts;
        let text = c.describe(self.station_names());
        self.message(format!("Contract complete: {text}. Paid {}.", c.pay()));
        self.sound(Sfx::Cash, 0.9);
    }

    fn call_tow(&mut self) {
        let cost = self.tow_cost().min(self.player.credits);
        let station = nearest_station(&self.stations, self.player.pos);
        let (name, pos) = (station.name.clone(), station.pos);
        let p = &mut self.player;
        p.credits -= cost;
        p.pos = pos + vec2(0.0, DOCK_RANGE * 0.6);
        p.vel = Vec2::ZERO;
        self.message(format!("A tug hauls you to {name}. Fee: ${cost}."));
        self.sound(Sfx::Dock, 0.8);
    }

    fn update_world(&mut self, dt: f32) {
        for a in &mut self.asteroids {
            a.update(dt);
            if a.vel.length_squared() > ROCK_CRUISE_SPEED * ROCK_CRUISE_SPEED {
                a.vel *= 1.0 - 0.15 * dt;
            }
            bounce(&mut a.pos, &mut a.vel);
            for s in &self.stations {
                let d = a.pos - s.pos;
                if d.length_squared() < STATION_CLEARANCE * STATION_CLEARANCE {
                    let n = d.normalize_or_zero();
                    let outward = a.vel.dot(n);
                    if outward < 20.0 {
                        a.vel += n * (20.0 - outward);
                    }
                }
            }
        }

        // Keep the rock population at ASTEROID_DENSITY. The player's neighborhood is
        // checked first, so mined-out areas refill just out of sight. Then the world
        // as a whole is topped up when low (catching up quickly, e.g. on an older,
        // sparser save) or, when rock collisions have splintered it past the target,
        // small fragments far out of sight are quietly dropped. Without that the
        // count grows without limit.
        self.asteroid_timer -= dt;
        if self.asteroid_timer <= 0.0 {
            self.asteroid_timer = 0.5;
            let me = self.player.pos;
            let local_floor = ASTEROID_DENSITY * TAU / 2.0 * LOCAL_ROCK_RANGE * LOCAL_ROCK_RANGE / 1.0e6 * LOCAL_ROCK_FLOOR;
            let local = self.asteroids.iter().filter(|a| a.pos.distance_squared(me) < LOCAL_ROCK_RANGE * LOCAL_ROCK_RANGE).count();
            for _ in 0..(local_floor as usize).saturating_sub(local).min(4) {
                self.spawn_asteroid_nearby();
            }
            let total = self.asteroids.len();
            if total < ASTEROID_TARGET {
                for _ in 0..(ASTEROID_TARGET - total).min(20) {
                    self.spawn_asteroid(Some((me, LOCAL_ROCK_RANGE)));
                }
            } else {
                self.trim_distant_fragments(total - ASTEROID_TARGET);
            }
        }

        let collecting = matches!(self.mode, Mode::Flying);
        let magnet = self.player.upgrades.magnet_range();
        let player = &mut self.player;
        let mut filled_up = false;
        let mut best: Option<Ore> = None;
        self.pickups.retain_mut(|pk| {
            // Ore nobody is near evaporates faster, so distant rock collisions
            // don't pile up loose pieces across the map.
            let far = pk.pos.distance_squared(player.pos) > FAR_AWAY * FAR_AWAY;
            pk.age += if far { dt * 4.0 } else { dt };
            pk.vel *= 1.0 - 0.9 * dt;
            if collecting && !player.cargo_full() {
                let to = player.pos - pk.pos;
                let d = to.length();
                if d < 18.0 {
                    player.cargo[pk.ore as usize] += 1;
                    filled_up |= player.cargo_full();
                    best = best.max(Some(pk.ore));
                    return false;
                }
                if d < magnet {
                    pk.vel += to / d * 900.0 * dt;
                }
            }
            pk.pos += pk.vel * dt;
            pk.age < Pickup::LIFETIME
        });
        if let Some(ore) = best {
            self.sound(if ore.is_rare() { Sfx::RarePickup } else { Sfx::Pickup }, 0.6);
        }
        if filled_up {
            self.message("Cargo hold full. Head to a station to sell.");
            self.sound(Sfx::Deny, 0.6);
        }

        self.particles.retain_mut(|pt| {
            pt.pos += pt.vel * dt;
            pt.life -= dt;
            pt.life > 0.0
        });
    }

    fn update_rivals(&mut self, dt: f32) {
        let player_targetable = matches!(self.mode, Mode::Flying) && !self.in_dock_range(self.player.pos);
        let listener = self.player.pos;
        let ships: Vec<ShipInfo> = self
            .rivals
            .iter()
            .map(|r| ShipInfo {
                id: r.id,
                pos: r.pos,
                vel: r.vel,
                pirate: r.pirate,
                exposed: !self.in_dock_range(r.pos),
            })
            .collect();
        let surroundings = Surroundings {
            ships: &ships,
            asteroids: &self.asteroids,
            pickups: &self.pickups,
            stations: &self.stations,
            player_pos: self.player.pos,
            player_vel: self.player.vel,
            player_targetable,
            view_half: vec2(screen_width(), screen_height()) / 2.0,
        };
        for r in &mut self.rivals {
            let was_revealed = r.revealed;
            let shots = r.update(dt, &surroundings);
            if let Some(v) = shots.first().and_then(|b| audible(listener, b.pos, 0.4)) {
                self.sounds.push((Sfx::EnemyLaser, v));
            }
            self.bullets.extend(shots);
            if r.revealed && !was_revealed {
                self.messages.push(Message::new(format!("{} is a pirate!", r.title())));
                self.sounds.push((Sfx::Alert, 0.7));
            }
        }

        for r in &mut self.rivals {
            bounce(&mut r.pos, &mut r.vel);
            for a in &self.asteroids {
                let min = a.radius + r.body_radius();
                let d = r.pos - a.pos;
                if d.length_squared() < min * min {
                    let n = d.normalize_or_zero();
                    r.pos = a.pos + n * min;
                    let vn = r.vel.dot(n);
                    if vn < 0.0 {
                        r.vel -= n * vn * 1.5;
                    }
                }
            }
            // Rivals scoop ore with a magnet much like the player's.
            if !r.is_full() {
                self.pickups.retain_mut(|pk| {
                    let to = r.pos - pk.pos;
                    let d = to.length();
                    if d < RIVAL_PICKUP_RADIUS && !r.is_full() {
                        r.cargo[pk.ore as usize] += 1;
                        return false;
                    }
                    if d < r.magnet_range() {
                        pk.vel += to / d * 900.0 * dt;
                    }
                    true
                });
            }
        }

        // Now and then a rival decides your full hold is easier than mining.
        if player_targetable {
            let fullness = cargo_total(&self.player.cargo) as f32 / self.player.upgrades.cargo_capacity() as f32;
            for r in &mut self.rivals {
                if r.mode != RivalMode::Hostile
                    && fullness > 0.4
                    && r.pos.distance(self.player.pos) < 550.0
                    && gen_range(0.0, 1.0) < 0.05 * dt
                {
                    r.provoke(20.0);
                    r.aggressor = true;
                    self.messages.push(Message::new(format!("{} wants your cargo!", r.title())));
                    self.sounds.push((Sfx::Alert, 0.7));
                }
            }
        }

        self.warlord_cooldown -= dt;
        self.rival_check -= dt;
        if self.rival_check <= 0.0 {
            self.rival_check = RIVAL_CHECK_SECS;
            self.bring_rival_closer();
            let warlord_around = self.rivals.iter().any(|r| r.boss);
            if player_targetable
                && !warlord_around
                && self.warlord_cooldown <= 0.0
                && self.danger() >= WARLORD_DANGER
                && gen_range(0.0, 1.0) < WARLORD_CHANCE
            {
                self.spawn_warlord();
            }
        }

        let waiting = self.rival_respawns.len();
        self.rival_respawns.retain_mut(|t| {
            *t -= dt;
            *t > 0.0
        });
        for _ in self.rival_respawns.len()..waiting {
            // Replace losses so the pirate share stays the same.
            let pirates = self.rivals.iter().filter(|r| r.pirate && !r.boss).count();
            self.spawn_rival(pirates < PIRATE_COUNT);
        }
    }

    /// If too few rivals are working near the player, moves the farthest calm one
    /// to a spot just out of sight, so they show up now and then without crowding.
    /// Rivals already nearby are never moved away.
    /// The moved ship is refitted for the local danger level, and out in dangerous
    /// space it's more likely to be a pirate.
    fn bring_rival_closer(&mut self) {
        let me = self.player.pos;
        let danger = self.danger();
        let wanted = RIVALS_NEARBY + ((RIVALS_NEARBY_DEEP - RIVALS_NEARBY) as f32 * danger).round() as usize;
        let nearby = self.rivals.iter().filter(|r| r.pos.distance(me) < LOCAL_RANGE).count();
        if nearby >= wanted {
            return;
        }
        // Ships with a price on their head stay where they are, so hunting them means going there.
        let targets: Vec<u32> = self
            .player
            .contracts
            .iter()
            .filter_map(|c| match c.job {
                Job::Bounty { target, .. } => Some(target),
                _ => None,
            })
            .collect();
        let want_pirate = gen_range(0.0, 1.0) < danger * 0.8;
        let movable = |r: &Rival| {
            r.mode != RivalMode::Hostile && !r.boss && !targets.contains(&r.id) && r.pos.distance(me) > LOCAL_RANGE * 2.0
        };
        let farthest_of = |pirate: bool| {
            (0..self.rivals.len())
                .filter(|&i| movable(&self.rivals[i]) && self.rivals[i].pirate == pirate)
                .max_by(|&a, &b| self.rivals[a].pos.distance(me).total_cmp(&self.rivals[b].pos.distance(me)))
        };
        let Some(i) = farthest_of(want_pirate).or_else(|| farthest_of(!want_pirate)) else { return };
        // Just beyond the edge of the screen, preferably up ahead, so the player
        // tends to run into them without seeing them pop in.
        let view = vec2(screen_width(), screen_height()).length() * 0.5;
        let heading = self.player.vel.y.atan2(self.player.vel.x);
        let moving = self.player.vel.length() > 50.0;
        for _ in 0..50 {
            let angle = if moving { heading + gen_range(-1.0, 1.0) } else { gen_range(0.0, TAU) };
            let p = me + dir(angle) * (view + gen_range(250.0, 1200.0));
            let inside = p.x.abs() < WORLD_HALF - 200.0 && p.y.abs() < WORLD_HALF - 200.0;
            let near_station = self.stations.iter().any(|s| s.pos.distance(p) < STATION_CLEARANCE);
            if inside && !near_station {
                let tier = tier_for(danger_at(&self.stations, p));
                let r = &mut self.rivals[i];
                r.pos = p;
                r.vel = Vec2::ZERO;
                r.refit(tier);
                return;
            }
        }
    }

    fn update_bullets(&mut self, dt: f32) {
        let player_exposed = matches!(self.mode, Mode::Flying) && !self.in_dock_range(self.player.pos);
        let listener = self.player.pos;
        let mut broken = Vec::new();
        // (rival index, who fired the killing shot)
        let mut killed: Vec<(usize, Owner)> = Vec::new();
        // Ships near a station are safe from everyone.
        let sheltered: Vec<bool> = self.rivals.iter().map(|r| self.in_dock_range(r.pos)).collect();

        for b in &mut self.bullets {
            if b.seeking {
                // Steer toward the nearest ship in reach, hostile ones first.
                let target = self
                    .rivals
                    .iter()
                    .filter(|r| r.pos.distance(b.pos) < MISSILE_LOCK_RANGE)
                    .min_by(|x, y| {
                        let score = |r: &Rival| r.pos.distance(b.pos) * if r.shows_hostile() { 0.5 } else { 1.0 };
                        score(x).total_cmp(&score(y))
                    });
                if let Some(t) = target {
                    let heading = b.vel.y.atan2(b.vel.x);
                    let want = (t.pos - b.pos).y.atan2((t.pos - b.pos).x);
                    b.vel = dir(turn_toward(heading, want, MISSILE_TURN * dt)) * MISSILE_SPEED;
                }
            }
            b.pos += b.vel * dt;
            b.life -= dt;
            if b.life <= 0.0 {
                continue;
            }
            // Momentum the shot hands to whatever it hits, along its flight.
            let push = b.vel.normalize_or_zero() * b.damage * IMPULSE_PER_DAMAGE;

            let rock = self
                .asteroids
                .iter_mut()
                .enumerate()
                .find(|(_, a)| a.pos.distance_squared(b.pos) < a.radius * a.radius);
            if let Some((i, a)) = rock {
                if b.seeking {
                    burst(&mut self.particles, b.pos, 18, 160.0, 0.5, 2.5, ORANGE);
                }
                a.hp -= b.damage;
                a.flash = 0.06;
                a.vel += push / Asteroid::mass(a.radius);
                b.life = 0.0;
                burst(&mut self.particles, b.pos, 4, 90.0, 0.3, 1.5, Color::from_rgba(150, 140, 128, 255));
                if let Some(v) = audible(listener, b.pos, 0.35) {
                    self.sounds.push((Sfx::Hit, v));
                }
                if a.hp <= 0.0 && !broken.contains(&i) {
                    broken.push(i);
                }
                continue;
            }

            match b.owner {
                Owner::Player => {
                    let hit = self
                        .rivals
                        .iter_mut()
                        .enumerate()
                        .find(|(_, r)| r.pos.distance(b.pos) < r.hit_radius());
                    if let Some((i, r)) = hit {
                        if b.seeking {
                            burst(&mut self.particles, b.pos, 24, 180.0, 0.6, 3.0, ORANGE);
                            self.sounds.push((Sfx::Boom, 0.7));
                        }
                        r.hull -= b.damage;
                        r.flash = 0.08;
                        r.vel += push / RIVAL_MASS;
                        b.life = 0.0;
                        self.sounds.push((Sfx::Hit, 0.4));
                        if !r.shows_hostile() {
                            self.messages.push(Message::new(format!("{} is coming for you!", r.title())));
                            self.sounds.push((Sfx::Alert, 0.7));
                        }
                        r.provoke(30.0);
                        if r.hull <= 0.0 && !killed.iter().any(|&(k, _)| k == i) {
                            killed.push((i, b.owner));
                        }
                    }
                }
                Owner::Rival(shooter) => {
                    // Rival shots hit other rivals too. Being shot on purpose starts a
                    // fight; stray mining fire just stings.
                    let hit = self
                        .rivals
                        .iter()
                        .enumerate()
                        .find(|&(i, r)| r.id != shooter && !sheltered[i] && r.pos.distance(b.pos) < r.hit_radius())
                        .map(|(i, r)| (i, r.id));
                    if let Some((i, victim)) = hit {
                        let deliberate = self.rivals.iter().any(|r| r.id == shooter && r.fighting() == Some(victim));
                        let r = &mut self.rivals[i];
                        r.hull -= b.damage;
                        r.flash = 0.08;
                        r.vel += push / RIVAL_MASS;
                        b.life = 0.0;
                        if let Some(v) = audible(listener, b.pos, 0.35) {
                            self.sounds.push((Sfx::Hit, v));
                        }
                        if deliberate {
                            r.provoke_by(shooter, 20.0);
                        }
                        if r.hull <= 0.0 && !killed.iter().any(|&(k, _)| k == i) {
                            killed.push((i, b.owner));
                        }
                        continue;
                    }
                    // Any rival's shot hurts, stray mining fire included; being
                    // caught in the crossfire doesn't make the shooter hostile.
                    if player_exposed && b.pos.distance(self.player.pos) < Player::HIT_RADIUS {
                        let shielded = self.player.shield > 0.0;
                        self.player.damage(b.damage);
                        self.player.vel += push / PLAYER_MASS;
                        b.life = 0.0;
                        let spark = if shielded { Color::from_rgba(110, 180, 255, 255) } else { Color::from_rgba(255, 120, 90, 255) };
                        burst(&mut self.particles, b.pos, 6, 120.0, 0.3, 2.0, spark);
                        self.sounds.push((Sfx::Hurt, 0.6));
                    }
                }
            }
        }
        self.bullets.retain(|b| b.life > 0.0);

        // Highest index first so swap_remove never disturbs an index still pending.
        broken.sort_unstable();
        for i in broken.into_iter().rev() {
            let a = self.asteroids.swap_remove(i);
            self.break_asteroid(a);
        }
        killed.sort_unstable_by_key(|&(i, _)| i);
        for (i, killer) in killed.into_iter().rev() {
            let r = self.rivals.swap_remove(i);
            let killer = match killer {
                Owner::Player => None,
                Owner::Rival(id) => Some(self.rivals.iter().find(|k| k.id == id).map_or("someone", |k| k.name())),
            };
            self.destroy_rival(r, killer);
        }
        if self.player.hull <= 0.0 && matches!(self.mode, Mode::Flying) {
            self.destroy_player();
        }
    }

    /// Removes up to `excess` of the smallest rocks that are far from the player.
    fn trim_distant_fragments(&mut self, excess: usize) {
        let me = self.player.pos;
        let mut far: Vec<usize> =
            (0..self.asteroids.len()).filter(|&i| self.asteroids[i].pos.distance(me) > FAR_AWAY).collect();
        far.sort_unstable_by(|&a, &b| self.asteroids[a].radius.total_cmp(&self.asteroids[b].radius));
        let mut doomed: Vec<usize> = far.into_iter().take(excess.min(20)).collect();
        doomed.sort_unstable();
        for i in doomed.into_iter().rev() {
            self.asteroids.swap_remove(i);
        }
    }

    /// Rocks that hit each other hard enough both break, exactly as if shot apart;
    /// gentler bumps just bounce. Sort-and-sweep along x keeps this cheap.
    fn collide_asteroids(&mut self) {
        let rocks = &self.asteroids;
        let left = |i: usize| rocks[i].pos.x - rocks[i].radius;
        let mut order: Vec<usize> = (0..rocks.len()).collect();
        order.sort_unstable_by(|&i, &j| left(i).total_cmp(&left(j)));
        let mut contacts = Vec::new();
        for (k, &i) in order.iter().enumerate() {
            let a = &rocks[i];
            for &j in &order[k + 1..] {
                if left(j) > a.pos.x + a.radius {
                    break;
                }
                let reach = a.radius + rocks[j].radius;
                if a.pos.distance_squared(rocks[j].pos) < reach * reach {
                    contacts.push((i, j));
                }
            }
        }

        let mut smashed = vec![false; self.asteroids.len()];
        for (i, j) in contacts {
            if smashed[i] || smashed[j] {
                continue;
            }
            let (a, b) = (&self.asteroids[i], &self.asteroids[j]);
            let delta = b.pos - a.pos;
            let dist = delta.length().max(0.01);
            let n = delta / dist;
            let closing = (a.vel - b.vel).dot(n);
            if closing >= ROCK_BREAK_SPEED && a.fresh <= 0.0 && b.fresh <= 0.0 {
                smashed[i] = true;
                smashed[j] = true;
                continue;
            }
            // Elastic bounce along the contact normal (mass ~ area), then push apart.
            let (ma, mb) = (a.radius * a.radius, b.radius * b.radius);
            let overlap = a.radius + b.radius - dist;
            let impulse = if closing > 0.0 { 2.0 * closing / (ma + mb) } else { 0.0 };
            let a = &mut self.asteroids[i];
            a.vel -= n * impulse * mb;
            a.pos -= n * overlap * mb / (ma + mb);
            let b = &mut self.asteroids[j];
            b.vel += n * impulse * ma;
            b.pos += n * overlap * ma / (ma + mb);
        }
        for i in (0..smashed.len()).rev().filter(|&i| smashed[i]) {
            let a = self.asteroids.swap_remove(i);
            self.break_asteroid(a);
        }
    }

    /// Splits a rock one step: bigger rocks shed more ore and more fragments.
    fn break_asteroid(&mut self, a: Asteroid) {
        // Expected yield grows with size: big rocks always give something, while
        // small fragments often crumble to plain dust.
        let expected = (a.radius - 12.0).max(0.0) / 11.0;
        let mut drops = expected as u32 + u32::from(gen_range(0.0, 1.0) < expected.fract());
        if a.radius >= 40.0 {
            drops = drops.max(1);
        }
        for _ in 0..drops {
            let offset = dir(gen_range(0.0, TAU)) * gen_range(0.0, a.radius * 0.5);
            let vel = a.vel + dir(gen_range(0.0, TAU)) * gen_range(20.0, 90.0);
            self.pickups.push(Pickup::new(a.pos + offset, vel, a.roll_ore()));
        }
        burst(&mut self.particles, a.pos, (a.radius * 0.6) as usize, 120.0, 0.8, 2.5, Color::from_rgba(110, 100, 90, 255));
        let (sfx, volume) = if a.radius >= 40.0 { (Sfx::Boom, 0.9) } else { (Sfx::Crack, 0.7) };
        self.sound_at(sfx, a.pos, volume);

        let pieces = if a.radius > 60.0 { 3 } else { 2 };
        let child_radius = a.radius * if pieces == 3 { 0.55 } else { 0.62 };
        if child_radius < Asteroid::MIN_RADIUS {
            return;
        }
        let base = gen_range(0.0, TAU);
        for k in 0..pieces {
            let d = dir(base + k as f32 * TAU / pieces as f32);
            let pos = a.pos + d * child_radius * 0.75;
            let vel = a.vel + d * gen_range(12.0, 30.0);
            let mut child = Asteroid::new(pos, child_radius * gen_range(0.9, 1.1), vel, a.ores.clone());
            child.fresh = 3.0;
            self.asteroids.push(child);
        }
    }

    /// `killer`: the rival that shot it down, or None if the player did.
    fn destroy_rival(&mut self, r: Rival, killer: Option<&str>) {
        burst(&mut self.particles, r.pos, 40, 220.0, 1.0, 3.0, ORANGE);
        burst(&mut self.particles, r.pos, 20, 120.0, 0.8, 2.0, YELLOW);
        self.sound_at(Sfx::Explosion, r.pos, 1.0);
        for ore in Ore::ALL {
            for _ in 0..r.cargo[ore as usize].min(12) {
                let vel = r.vel * 0.5 + dir(gen_range(0.0, TAU)) * gen_range(30.0, 110.0);
                self.pickups.push(Pickup::new(r.pos, vel, ore));
            }
        }
        if r.boss {
            // A warlord's hoard: a spray of the rarest ores.
            for _ in 0..30 {
                let vel = r.vel * 0.5 + dir(gen_range(0.0, TAU)) * gen_range(40.0, 160.0);
                self.pickups.push(Pickup::new(r.pos, vel, Ore::ALL[gen_range(6, ORE_COUNT)]));
            }
        }
        let rating = r.upgrades.rating() as u32;
        let wanted = self
            .player
            .contracts
            .iter()
            .position(|c| matches!(c.job, Job::Bounty { target, .. } if target == r.id));
        if let Some(killer) = killer {
            // Someone else got there first: no bounty, no salvage, and any contract on it is void.
            if r.pos.distance(self.player.pos) < FAR_AWAY {
                self.message(format!("{killer} destroyed {}.", r.title()));
            }
            if let Some(i) = wanted {
                self.player.contracts.remove(i);
                self.message(format!("Your bounty on {} is void: {killer} got them first.", r.title()));
            }
        } else {
            if r.aggressor {
                // Tougher ships pay more: from the base bounty at Lv0 up to 6x at the top.
                let bounty = RIVAL_BOUNTY * (2 + rating) / 2;
                let bounty = if r.boss { bounty * 8 } else if r.pirate { bounty * 2 } else { bounty };
                self.player.credits += bounty;
                self.message(format!("Destroyed {}. Bounty paid: ${bounty}.", r.title()));
                self.sound(Sfx::Cash, 0.8);
            } else {
                self.message(format!("Destroyed {}. No bounty, since you fired first.", r.title()));
            }
            // Pirate ships are worth stripping for parts.
            let parts = if r.boss { 20 } else if r.pirate { gen_range(0, rating / 3 + 2) } else { 0 };
            if parts > 0 {
                self.player.parts += parts;
                self.message(format!("Salvaged {parts} parts from the wreck."));
            }
            if let Some(i) = wanted {
                let c = self.player.contracts.remove(i);
                self.complete(&c);
            }
        }
        // Nobody else will collect on a dead ship.
        for s in &mut self.stations {
            s.offers.retain(|c| !matches!(c.job, Job::Bounty { target, .. } if target == r.id));
        }
        if r.boss {
            self.warlord_cooldown = WARLORD_COOLDOWN;
        } else {
            self.rival_respawns.push(RIVAL_RESPAWN_SECS);
        }
    }

    /// Ships are solid to each other: overlapping ships (player included, while
    /// flying) are pushed apart by mass and bounce off. A real knock damages both
    /// ships, the heavier one dealing more, except inside a station's dock ring, and
    /// sometimes leaves the other ship looking for a fight.
    fn collide_ships(&mut self) {
        struct Body {
            pos: Vec2,
            vel: Vec2,
            radius: f32,
            inv_mass: f32,
        }
        let flying = matches!(self.mode, Mode::Flying);
        let mut bodies: Vec<Body> = Vec::with_capacity(self.rivals.len() + 1);
        if flying {
            let p = &self.player;
            bodies.push(Body { pos: p.pos, vel: p.vel, radius: Player::HIT_RADIUS, inv_mass: 1.0 / PLAYER_MASS });
        }
        let first_rival = bodies.len();
        bodies.extend(self.rivals.iter().map(|r| Body {
            pos: r.pos,
            vel: r.vel,
            radius: r.body_radius(),
            inv_mass: 1.0 / (RIVAL_MASS * r.body_mass()),
        }));

        // (body i, body j, closing speed, contact point) for every real knock.
        let mut knocks: Vec<(usize, usize, f32, Vec2)> = Vec::new();
        // A couple of passes settle ships crowded three or more deep.
        for _ in 0..2 {
            for i in 0..bodies.len() {
                for j in i + 1..bodies.len() {
                    let (head, tail) = bodies.split_at_mut(j);
                    let (a, b) = (&mut head[i], &mut tail[0]);
                    let reach = a.radius + b.radius;
                    let delta = b.pos - a.pos;
                    let dist_sq = delta.length_squared();
                    if dist_sq >= reach * reach {
                        continue;
                    }
                    let dist = dist_sq.sqrt();
                    // Exactly stacked ships have no direction between them; pick one.
                    let n = if dist > 0.001 { delta / dist } else { dir(gen_range(0.0, TAU)) };
                    let total = a.inv_mass + b.inv_mass;
                    let overlap = reach - dist;
                    a.pos -= n * overlap * a.inv_mass / total;
                    b.pos += n * overlap * b.inv_mass / total;
                    let closing = (a.vel - b.vel).dot(n);
                    if closing > 0.0 {
                        let impulse = closing * (1.0 + SHIP_BOUNCE) / total;
                        a.vel -= n * impulse * a.inv_mass;
                        b.vel += n * impulse * b.inv_mass;
                        // The bounce leaves them separating, so a knock is only recorded once.
                        if closing > BUMP_MIN_SPEED {
                            knocks.push((i, j, closing, a.pos + n * a.radius));
                        }
                    }
                }
            }
        }

        if flying {
            self.player.pos = bodies[0].pos;
            self.player.vel = bodies[0].vel;
        }
        for (r, b) in self.rivals.iter_mut().zip(&bodies[first_rival..]) {
            r.pos = b.pos;
            r.vel = b.vel;
        }

        // Body index to rival index; None is the player.
        let rival_at = |i: usize| (i >= first_rival).then(|| i - first_rival);
        let mut killed: Vec<(usize, Option<&'static str>)> = Vec::new();
        for (i, j, closing, at) in knocks {
            if self.in_dock_range(at) {
                continue;
            }
            let base = BUMP_DAMAGE + closing * BUMP_DAMAGE_PER_SPEED;
            let mass = |k: usize| 1.0 / bodies[k].inv_mass;
            let share = |k: usize, other: usize| base * 2.0 * mass(other) / (mass(k) + mass(other));
            burst(&mut self.particles, at, 8, 130.0, 0.35, 2.0, WHITE);
            self.sound_at(Sfx::Bump, at, (closing / 250.0).clamp(0.25, 1.0));
            // Harder knocks are likelier to start a fight.
            let anger_chance = (BUMP_ANGER_CHANCE + closing / 500.0).min(0.8);

            for (me, other) in [(i, j), (j, i)] {
                let damage = share(me, other);
                let other_id = rival_at(other).map(|o| self.rivals[o].id);
                let other_name = rival_at(other).map(|o| self.rivals[o].name());
                match rival_at(me) {
                    None => {
                        let p = &mut self.player;
                        if p.invuln <= 0.0 {
                            p.damage(damage);
                            p.invuln = 0.4;
                            self.sound(Sfx::Hurt, 0.5);
                        }
                    }
                    Some(k) => {
                        let r = &mut self.rivals[k];
                        if r.bump_cooldown <= 0.0 {
                            r.hull -= damage;
                            r.flash = 0.08;
                            r.bump_cooldown = 0.4;
                            if r.hull <= 0.0 && !killed.iter().any(|&(d, _)| d == k) {
                                killed.push((k, other_name));
                            }
                        }
                        if gen_range(0.0, 1.0) >= anger_chance {
                            continue;
                        }
                        match other_id {
                            // Turning on the player, unless it already has.
                            None if !(r.mode == RivalMode::Hostile && r.foe.is_none()) => {
                                r.provoke(15.0);
                                r.aggressor = true;
                                let msg = format!("{} didn't take kindly to that!", r.title());
                                self.message(msg);
                                self.sound(Sfx::Alert, 0.7);
                            }
                            None => {}
                            Some(id) => r.provoke_by(id, 15.0),
                        }
                    }
                }
            }
        }

        killed.sort_unstable_by_key(|&(k, _)| k);
        for (k, killer) in killed.into_iter().rev() {
            let r = self.rivals.swap_remove(k);
            self.destroy_rival(r, killer);
        }
        if self.player.hull <= 0.0 && matches!(self.mode, Mode::Flying) {
            self.destroy_player();
        }
    }

    fn collide_player(&mut self) {
        if !matches!(self.mode, Mode::Flying) {
            return;
        }
        let safe = self.in_dock_range(self.player.pos);
        let p = &mut self.player;
        let mut hardest = 0.0f32;
        for a in &mut self.asteroids {
            let min = a.radius + Player::HIT_RADIUS;
            let d = p.pos - a.pos;
            if d.length_squared() >= min * min {
                continue;
            }
            let n = d.try_normalize().unwrap_or(Vec2::X);
            p.pos = a.pos + n * min;
            let vn = (p.vel - a.vel).dot(n);
            if vn < 0.0 {
                p.vel -= n * vn * 1.6;
                a.vel += n * vn * 0.15;
                let impact = -vn;
                hardest = hardest.max(impact);
                if impact > 110.0 && p.invuln <= 0.0 && !safe {
                    p.damage((impact - 110.0) * 0.15);
                    p.invuln = 0.4;
                    burst(&mut self.particles, p.pos - n * 10.0, 10, 140.0, 0.4, 2.0, WHITE);
                }
            }
        }
        // Scraping along a rock makes tiny contacts every frame; only real knocks are heard.
        if hardest > 25.0 {
            self.sound(Sfx::Bump, (hardest / 250.0).clamp(0.2, 1.0));
        }
        if self.player.hull <= 0.0 {
            self.destroy_player();
        }
    }

    fn destroy_player(&mut self) {
        let p = &mut self.player;
        p.hull = 0.0;
        burst(&mut self.particles, p.pos, 60, 260.0, 1.4, 3.0, ORANGE);
        burst(&mut self.particles, p.pos, 30, 140.0, 1.0, 2.0, Player::COLOR);
        for ore in Ore::ALL {
            for _ in 0..p.cargo[ore as usize] {
                let vel = p.vel * 0.3 + dir(gen_range(0.0, TAU)) * gen_range(20.0, 120.0);
                self.pickups.push(Pickup::new(p.pos, vel, ore));
            }
        }
        p.cargo = [0; ORE_COUNT];
        self.mode = Mode::Dead { timer: 3.0 };
        self.message("Ship destroyed! Your cargo is drifting where you went down.");
        self.sound(Sfx::Explosion, 1.0);
    }

    fn respawn_player(&mut self) {
        let home = &self.stations[self.home];
        let (name, pos) = (home.name.clone(), home.pos);
        let p = &mut self.player;
        let fee = p.credits / 10;
        p.credits -= fee;
        p.pos = pos + vec2(0.0, PARK_RADIUS);
        p.vel = Vec2::ZERO;
        p.hull = p.upgrades.max_hull();
        p.fuel = p.fuel.max(p.upgrades.max_fuel() * 0.5);
        p.invuln = 2.0;
        self.mode = Mode::Flying;
        self.message(format!("Insurance put you in a new hull at {name}. Deductible: ${fee}."));
    }

    pub fn draw(&self, sprites: &Sprites) {
        clear_background(Color::from_rgba(5, 7, 14, 255));
        let cam = self.player.pos;
        self.starfield.draw(cam);

        // Positive y zoom keeps world y pointing down, same as screen space.
        set_camera(&Camera2D {
            target: cam,
            zoom: vec2(2.0 / screen_width(), 2.0 / screen_height()),
            ..Default::default()
        });
        let view_radius = vec2(screen_width(), screen_height()).length() * 0.5 + 40.0;
        let visible = |p: Vec2, r: f32| p.distance(cam) < view_radius + r;
        let stations: Vec<&Station> = self.stations.iter().filter(|s| visible(s.pos, DOCK_RANGE)).collect();
        let rivals: Vec<&Rival> = self.rivals.iter().filter(|r| visible(r.pos, 30.0)).collect();
        let p = &self.player;
        let blink = p.invuln > 0.0 && (self.time * 16.0) as i32 % 2 == 0;
        let show_player = !matches!(self.mode, Mode::Dead { .. }) && !blink;

        // Lit sprites go through the lighting shader; everything else is drawn plainly,
        // so drawing alternates between the two in layers.
        let edge = WORLD_HALF + 12.0;
        draw_rectangle_lines(-edge, -edge, edge * 2.0, edge * 2.0, 4.0, Color::new(0.7, 0.2, 0.2, 0.5));
        for s in &stations {
            draw_docking_ring(s, self.time);
        }

        sprites.begin_lit();
        for s in &stations {
            sprites.draw(&sprites.station, s.pos, station_spin(self.time), STATION_SCALE, 0.0);
        }
        for a in self.asteroids.iter().filter(|a| visible(a.pos, a.radius * 1.2)) {
            a.draw(sprites);
        }
        sprites.end_lit();

        for s in &stations {
            draw_station_lights(s, self.time);
        }
        for pk in self.pickups.iter().filter(|pk| visible(pk.pos, 20.0)) {
            pk.draw();
        }
        for b in &self.bullets {
            b.draw();
        }
        let ship = &sprites.player[p.upgrades.hull as usize];
        for r in &rivals {
            r.draw_exhaust(sprites);
        }
        if show_player && p.thrusting {
            let scale = if p.boosting { SHIP_SCALE * 1.6 } else { SHIP_SCALE };
            draw_exhaust(p.pos, p.angle, &ship.nozzles, scale);
        }

        sprites.begin_lit();
        for r in &rivals {
            r.draw_hull(sprites);
        }
        if show_player {
            sprites.draw(ship, p.pos, p.angle, SHIP_SCALE, 0.0);
        }
        sprites.end_lit();

        if show_player && p.shield > 0.0 {
            let strength = p.shield / p.upgrades.max_shield().max(1.0);
            let flicker = if p.shield_delay > 2.7 { 0.5 } else { 0.0 };
            draw_circle_lines(p.pos.x, p.pos.y, 26.0, 1.5, Color::new(0.4, 0.7, 1.0, 0.15 + 0.35 * strength + flicker));
        }
        for r in &rivals {
            r.draw_label(self.scanned(r));
        }
        for pt in &self.particles {
            pt.draw();
        }

        set_default_camera();
        hud::draw(self);
    }
}

fn station_spin(time: f32) -> f32 {
    time * 0.12
}

/// A slowly turning dashed ring marks docking range; it's the only ring.
fn draw_docking_ring(station: &Station, time: f32) {
    let c = station.pos;
    let segments = 48;
    let turn = time * 0.05;
    for i in (0..segments).step_by(2) {
        let a0 = turn + i as f32 / segments as f32 * TAU;
        let a1 = turn + (i + 1) as f32 / segments as f32 * TAU;
        let (p0, p1) = (c + dir(a0) * DOCK_RANGE, c + dir(a1) * DOCK_RANGE);
        draw_line(p0.x, p0.y, p1.x, p1.y, 2.0, Color::new(0.35, 0.85, 0.5, 0.45));
    }
}

/// Blinking beacons at the arm tips, and the station's name.
fn draw_station_lights(station: &Station, time: f32) {
    let c = station.pos;
    for k in 0..4 {
        let tip = c + dir(station_spin(time) + k as f32 * TAU / 4.0) * STATION_RADIUS;
        if ((time * 1.5) as usize + k).is_multiple_of(4) {
            draw_glow(tip, 2.5, Color::new(0.5, 1.0, 0.6, 1.0), 0.8);
            draw_circle(tip.x, tip.y, 2.0, WHITE);
        }
    }
    let w = measure_text(&station.name, None, 18, 1.0).width;
    draw_text(&station.name, c.x - w / 2.0, c.y + STATION_RADIUS + 34.0, 18.0, Color::new(0.6, 0.9, 0.7, 0.85));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::{Upgrade, Upgrades};

    /// Coasts (or thrusts straight away from the station) with the same per-frame
    /// physics as `update_player`. Returns final offset from the station, speed,
    /// and total angle swept around it (positive = clockwise on screen).
    fn fly(mut pos: Vec2, mut vel: Vec2, thrust_out: bool, secs: f32) -> (Vec2, f32, f32) {
        let dt = 1.0 / 60.0;
        let max_speed = Upgrades::default().max_speed();
        let mut swept = 0.0;
        let mut angle = pos.y.atan2(pos.x);
        for _ in 0..(secs / dt) as usize {
            if thrust_out {
                vel += pos.normalize() * Upgrades::default().thrust() * dt;
            }
            vel = station_pull(pos, vel, Vec2::ZERO, thrust_out, dt);
            vel *= 1.0 - 0.15 * dt;
            vel = vel.clamp_length_max(max_speed);
            pos += vel * dt;
            let a = pos.y.atan2(pos.x);
            swept += (a - angle + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
            angle = a;
        }
        (pos, vel.length(), swept)
    }

    #[test]
    fn coasting_in_from_the_left_across_the_top_parks_clockwise() {
        let (pos, speed, swept) = fly(vec2(-450.0, -180.0), vec2(320.0, 0.0), false, 30.0);
        assert!((pos.length() - PARK_RADIUS).abs() < 15.0, "parked at r={}", pos.length());
        assert!(pos.length() < DOCK_RANGE);
        assert!(speed < 5.0, "still moving at {speed}");
        assert!(swept > 1.0, "should swing clockwise, swept {swept}");
    }

    #[test]
    fn coasting_in_from_the_right_across_the_top_parks_counter_clockwise() {
        let (pos, speed, swept) = fly(vec2(450.0, -180.0), vec2(-320.0, 0.0), false, 30.0);
        assert!((pos.length() - PARK_RADIUS).abs() < 15.0, "parked at r={}", pos.length());
        assert!(speed < 5.0, "still moving at {speed}");
        assert!(swept < -1.0, "should swing counter-clockwise, swept {swept}");
    }

    #[test]
    fn head_on_approach_sinks_straight_in() {
        let (pos, speed, swept) = fly(vec2(0.0, -450.0), vec2(0.0, 320.0), false, 30.0);
        assert!((pos.length() - PARK_RADIUS).abs() < 15.0, "parked at r={}", pos.length());
        assert!(speed < 5.0);
        assert!(swept.abs() < 0.2, "head-on shouldn't orbit, swept {swept}");
    }

    #[test]
    fn base_engine_can_break_away_from_parking() {
        let (pos, _, _) = fly(vec2(PARK_RADIUS, 0.0), Vec2::ZERO, true, 3.0);
        assert!(pos.length() > DOCK_RANGE, "only reached r={}", pos.length());
    }

    /// Holds the trigger (and optionally thrust) for `secs` from a standstill, with
    /// the same per-frame physics as `update_player`. Returns forward speed
    /// (negative means pushed backward).
    fn fire_from_rest(u: &Upgrades, thrusting: bool, secs: f32) -> f32 {
        let dt = 1.0 / 60.0;
        let (mut vel, mut cooldown) = (Vec2::ZERO, 0.0);
        let forward = Vec2::X;
        for _ in 0..(secs / dt) as usize {
            if thrusting {
                vel += forward * u.thrust() * dt;
            }
            vel *= 1.0 - 0.15 * dt;
            vel = vel.clamp_length_max(u.max_speed());
            cooldown -= dt;
            if cooldown <= 0.0 {
                cooldown = u.fire_interval();
                vel -= forward * u.recoil() * u.barrels() as f32;
            }
        }
        vel.x
    }

    fn upgraded(laser: u8, fire_rate: u8, barrels: u8) -> Upgrades {
        let mut u = Upgrades::default();
        for (kind, n) in [(Upgrade::Laser, laser), (Upgrade::FireRate, fire_rate), (Upgrade::Barrels, barrels)] {
            for _ in 0..n {
                u.raise(kind);
            }
        }
        u
    }

    #[test]
    fn weak_lasers_have_no_recoil() {
        assert_eq!(fire_from_rest(&upgraded(2, 5, 2), false, 10.0), 0.0);
    }

    #[test]
    fn recoil_is_gentle_at_first_and_builds_momentum_when_maxed() {
        let first = -fire_from_rest(&upgraded(3, 0, 0), false, 10.0);
        assert!(first > 1.0 && first < 45.0, "level 3 drift {first}");
        let maxed = -fire_from_rest(&upgraded(5, 5, 2), false, 10.0);
        assert!(maxed > 150.0, "fully upgraded only reached {maxed}");
    }

    #[test]
    fn thrusting_forward_beats_recoil() {
        assert!(fire_from_rest(&upgraded(5, 5, 2), true, 5.0) > 50.0);
    }
}
