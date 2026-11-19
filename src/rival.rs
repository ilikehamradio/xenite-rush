use std::f32::consts::TAU;

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use serde::{Deserialize, Serialize};

use crate::entities::*;
use crate::sprites::{SHIP_SCALE, Sprites};
use crate::game::{DOCK_RANGE, Station, nearest_station};
use crate::shop::{HullClass, Upgrades};

pub const BULLET_SPEED: f32 = 620.0;

/// Miners first, then pirates from PIRATE_START on.
pub const NAMES: [&str; 22] = [
    "Kestrel", "Rustbucket", "Magpie", "Old Tom", "Grinder", "Vega-7", "Scrapjack", "Halcyon",
    "Moth", "Big Sal", "Tinker", "Nomad", "Crowbar", "Lucky Seven", "Juniper", "Sable",
    "Dusty", "Corvus", "Wren", "Blue Heron", "Gus", "Marlowe",
];
/// Pirates' names and ships look like any miner's, so nothing gives them away early.
pub const PIRATE_START: usize = 14;
/// A pirate only notices the player once it is well inside the screen, so the
/// player gets to see it coming; after that it keeps chasing within this range.
const PIRATE_SIGHT: f32 = 1100.0;
/// Fraction of the half-screen a pirate must be inside before it notices you.
const PIRATE_NOTICE_FRACTION: f32 = 0.8;
/// How close a miner has to be before a pirate considers it prey.
const PREY_RANGE: f32 = 650.0;
/// Chance per second that a pirate goes after a miner in range.
const PREY_CHANCE: f32 = 0.25;
/// Paint schemes; each gets its own generated sprite.
pub const COLORS: [(u8, u8, u8); 6] = [
    (230, 200, 70),
    (200, 120, 70),
    (90, 200, 220),
    (190, 190, 215),
    (225, 150, 200),
    (240, 240, 140),
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RivalMode {
    Mining,
    Returning,
    Hostile,
}

/// What a rival can see when deciding what to do this frame.
pub struct Surroundings<'a> {
    pub asteroids: &'a [Asteroid],
    pub pickups: &'a [Pickup],
    pub stations: &'a [Station],
    pub player_pos: Vec2,
    pub player_vel: Vec2,
    /// False while the player is docked, dead, or within docking range of a station.
    pub player_targetable: bool,
    /// Half the screen size in world units (the camera is 1:1 on the player).
    pub view_half: Vec2,
    /// Every rival ship, so rivals can pick fights with each other.
    pub ships: &'a [ShipInfo],
}

/// What other rivals can see of a ship.
pub struct ShipInfo {
    pub id: u32,
    pub pos: Vec2,
    pub vel: Vec2,
    pub pirate: bool,
    /// False within docking range of a station, where nobody can be hurt.
    pub exposed: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Rival {
    pub id: u32,
    pub name_index: usize,
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub hull: f32,
    pub cargo: Cargo,
    pub mode: RivalMode,
    /// True if this rival started the fight, which makes it worth a bounty.
    pub aggressor: bool,
    /// Pirates attack on sight instead of minding their own business.
    #[serde(default)]
    pub pirate: bool,
    /// A pirate looks like a miner, even while closing in, until its first shot at the player.
    #[serde(default)]
    pub revealed: bool,
    /// Same upgrades the player can buy, rolled for how dangerous the area is.
    #[serde(default = "Upgrades::random")]
    pub upgrades: Upgrades,
    /// A pirate warlord: much bigger, tougher and better paid than any other ship.
    #[serde(default)]
    pub boss: bool,
    /// While hostile: the rival ship it is fighting, or None for the player.
    #[serde(default)]
    pub foe: Option<u32>,
    #[serde(skip)]
    pub flash: f32,
    anger: f32,
    #[serde(skip)]
    fire_cooldown: f32,
    #[serde(skip)]
    thrusting: bool,
    unload_timer: f32,
    /// Seconds of immunity to collision damage left, so one bump only hurts once.
    #[serde(skip)]
    pub bump_cooldown: f32,
}

impl Rival {
    const HIT_RADIUS: f32 = 19.0;
    const BODY_RADIUS: f32 = 16.0;
    /// How much bigger a warlord is drawn and hit than an ordinary ship.
    const BOSS_SCALE: f32 = 1.7;
    /// How much of the player's motion a hostile ship leads its shots by; under 1
    /// means moving targets tend to be missed behind.
    const LEAD_FRACTION: f32 = 0.6;
    /// Random scatter (radians either way) on hostile shots.
    const COMBAT_SPREAD: f32 = 0.08;

    pub fn new(id: u32, name_index: usize, pos: Vec2, tier: u8, boss: bool) -> Self {
        let mut upgrades = Upgrades::rolled(tier);
        if boss {
            upgrades.hull = HullClass::Gunship;
        }
        let mut rival = Self {
            id,
            name_index: name_index % NAMES.len(),
            pos,
            vel: Vec2::ZERO,
            angle: gen_range(0.0, TAU),
            hull: 0.0,
            cargo: [0; ORE_COUNT],
            mode: RivalMode::Mining,
            aggressor: false,
            pirate: name_index % NAMES.len() >= PIRATE_START,
            revealed: false,
            upgrades,
            boss,
            foe: None,
            flash: 0.0,
            anger: 0.0,
            fire_cooldown: 0.0,
            thrusting: false,
            unload_timer: 0.0,
            bump_cooldown: 0.0,
        };
        rival.hull = rival.max_hull();
        rival.revealed = boss;
        rival
    }

    /// Re-outfits the ship for a new area, as if a different crew had turned up.
    pub fn refit(&mut self, tier: u8) {
        self.upgrades = Upgrades::rolled(tier);
        self.hull = self.max_hull();
    }

    pub fn name(&self) -> &'static str {
        NAMES[self.name_index]
    }

    /// Name as shown to the player.
    pub fn title(&self) -> String {
        if self.boss { format!("Warlord {}", self.name()) } else { self.name().to_string() }
    }

    fn scale(&self) -> f32 {
        if self.boss { Self::BOSS_SCALE } else { 1.0 }
    }

    pub fn hit_radius(&self) -> f32 {
        Self::HIT_RADIUS * self.scale()
    }

    /// Solid size for bumping into rocks and other ships: a little inside the hit
    /// radius, so ships can pass close without looking jammed together.
    pub fn body_radius(&self) -> f32 {
        Self::BODY_RADIUS * self.scale()
    }

    /// Relative mass in collisions; a warlord shoves ordinary ships aside.
    pub fn body_mass(&self) -> f32 {
        self.scale() * self.scale()
    }

    /// Turns on the player.
    pub fn provoke(&mut self, seconds: f32) {
        if self.foe.is_some() {
            self.anger = 0.0;
        }
        self.anger = self.anger.max(seconds);
        self.mode = RivalMode::Hostile;
        self.foe = None;
    }

    /// Turns on another rival ship. Doesn't override a fight with the player.
    pub fn provoke_by(&mut self, id: u32, seconds: f32) {
        if self.mode == RivalMode::Hostile && self.foe.is_none() {
            return;
        }
        if self.foe != Some(id) {
            self.anger = 0.0;
        }
        self.anger = self.anger.max(seconds);
        self.mode = RivalMode::Hostile;
        self.foe = Some(id);
    }

    /// The rival ship this one is currently fighting, if any.
    pub fn fighting(&self) -> Option<u32> {
        if self.mode == RivalMode::Hostile { self.foe } else { None }
    }

    pub fn is_full(&self) -> bool {
        cargo_total(&self.cargo) >= self.upgrades.cargo_capacity() + 5
    }

    // Rival stats follow the player's upgrade formulas, offset so that a level-0
    // rival matches the original fixed-stat rivals.

    /// Hull grows faster with level than the player's, so tough rivals take some
    /// shooting down even by a maxed-out ship.
    pub fn max_hull(&self) -> f32 {
        let hull = (self.upgrades.max_hull() - 10.0) * (1.0 + self.upgrades.rating() as f32 * 0.10);
        if self.boss { hull * 3.5 } else { hull }
    }

    /// Damage grows slower than the player's: a top-level rival with three barrels
    /// at the player's own damage would kill anything in a second.
    fn damage(&self) -> f32 {
        7.0 + (self.upgrades.laser_damage() - 10.0) * 0.3
    }

    /// Seconds between volleys, 0.45 at level 0 and shrinking more gently than the player's.
    fn fire_interval(&self) -> f32 {
        0.45 * (self.upgrades.fire_interval() / 0.3).sqrt()
    }

    pub fn magnet_range(&self) -> f32 {
        self.upgrades.magnet_range() + 20.0
    }

    fn max_speed(&self) -> f32 {
        self.upgrades.max_speed() - 30.0
    }

    fn accel(&self) -> f32 {
        self.upgrades.thrust() - 20.0
    }

    /// Slower while fighting, so a strafing player can stay ahead of the guns.
    fn turn_rate(&self) -> f32 {
        let extra = if self.mode == RivalMode::Hostile { 1.8 } else { 0.6 };
        self.upgrades.turn_rate() - extra
    }

    /// Runs the rival's brain and movement; returns the shots it fired, if any.
    pub fn update(&mut self, dt: f32, s: &Surroundings) -> Vec<Bullet> {
        self.fire_cooldown -= dt;
        self.flash = (self.flash - dt).max(0.0);
        self.bump_cooldown = (self.bump_cooldown - dt).max(0.0);

        // A pirate starts attacking once it's on screen, keeps at it for as long as
        // the player stays in sight, and gives up a few seconds after losing them.
        let offset = (self.pos - s.player_pos).abs();
        let on_screen = offset.cmplt(s.view_half * PIRATE_NOTICE_FRACTION).all();
        let chasing_player = self.mode == RivalMode::Hostile && self.foe.is_none();
        let in_sight = if chasing_player { offset.length() < PIRATE_SIGHT } else { on_screen };
        if self.pirate && s.player_targetable && in_sight {
            self.provoke(6.0);
            self.aggressor = true;
        }

        // Pirates also prey on any miner that strays too close.
        if self.pirate && self.mode != RivalMode::Hostile && gen_range(0.0, 1.0) < PREY_CHANCE * dt {
            let prey = s
                .ships
                .iter()
                .filter(|o| o.id != self.id && !o.pirate && o.exposed && o.pos.distance(self.pos) < PREY_RANGE)
                .min_by(|a, b| a.pos.distance_squared(self.pos).total_cmp(&b.pos.distance_squared(self.pos)));
            if let Some(o) = prey {
                self.provoke_by(o.id, 15.0);
                self.aggressor = true;
            }
        }

        let foe = self.foe.and_then(|id| s.ships.iter().find(|o| o.id == id));
        if self.mode == RivalMode::Hostile {
            self.anger -= dt;
            let lost = match self.foe {
                None => !s.player_targetable,
                Some(_) => foe.is_none_or(|o| !o.exposed || o.pos.distance(self.pos) > PIRATE_SIGHT),
            };
            if self.anger <= 0.0 || lost {
                self.mode = RivalMode::Mining;
                self.anger = 0.0;
                self.aggressor = false;
                self.foe = None;
            }
        }
        if self.mode == RivalMode::Mining && self.is_full() {
            self.mode = RivalMode::Returning;
        }

        let (target, standoff, aim) = match self.mode {
            RivalMode::Hostile => {
                let (pos, vel) = match (self.foe, foe) {
                    (Some(_), Some(o)) => (o.pos, o.vel),
                    _ => (s.player_pos, s.player_vel),
                };
                let dist = self.pos.distance(pos);
                let lead = pos + (vel - self.vel) * (dist / BULLET_SPEED) * Self::LEAD_FRACTION;
                (pos, 220.0, Some(lead))
            }
            RivalMode::Returning => {
                let home = nearest_station(s.stations, self.pos).pos;
                if self.pos.distance(home) < DOCK_RANGE {
                    self.unload_timer += dt;
                    if self.unload_timer > 2.0 {
                        self.cargo = [0; ORE_COUNT];
                        self.unload_timer = 0.0;
                        self.mode = RivalMode::Mining;
                    }
                }
                (home, 0.0, None)
            }
            RivalMode::Mining => self.mining_target(s),
        };

        self.steer(target, standoff, aim, dt);

        let Some(aim) = aim else { return Vec::new() };
        let to_aim = aim - self.pos;
        let facing = dir(self.angle);
        if self.fire_cooldown > 0.0 || to_aim.length() >= 650.0 || facing.dot(to_aim.normalize_or_zero()) <= 0.97 {
            return Vec::new();
        }
        let hostile = self.mode == RivalMode::Hostile;
        // Opening fire on the player, or on a miner in plain view, gives a pirate away.
        if hostile && self.pirate && (self.foe.is_none() || on_screen) {
            self.revealed = true;
        }
        let interval = self.fire_interval();
        self.fire_cooldown = if hostile { interval } else { interval * 1.3 };
        let damage = self.damage();
        let side = vec2(-facing.y, facing.x);
        self.upgrades
            .barrel_layout()
            .iter()
            .map(|&(offset, angle)| {
                let scatter = if hostile { gen_range(-Self::COMBAT_SPREAD, Self::COMBAT_SPREAD) } else { 0.0 };
                let aim = dir(self.angle + angle + scatter);
                Bullet {
                    pos: self.pos + (facing * 14.0 + side * offset) * self.scale(),
                    vel: aim * BULLET_SPEED + self.vel,
                    life: 1.1,
                    damage,
                    owner: Owner::Rival(self.id),
                    seeking: false,
                }
            })
            .collect()
    }

    /// Hostility the player can see: a pirate hides it until it opens fire.
    pub fn shows_hostile(&self) -> bool {
        self.mode == RivalMode::Hostile && self.foe.is_none() && (!self.pirate || self.revealed)
    }

    /// Loose ore nearby beats shooting a new rock.
    fn mining_target(&self, s: &Surroundings) -> (Vec2, f32, Option<Vec2>) {
        let nearest = |p: Vec2| p.distance_squared(self.pos);
        let pickup = s
            .pickups
            .iter()
            .filter(|p| p.pos.distance(self.pos) < 500.0)
            .min_by(|a, b| nearest(a.pos).total_cmp(&nearest(b.pos)));
        if let Some(p) = pickup {
            return (p.pos, 0.0, None);
        }
        match s.asteroids.iter().min_by(|a, b| nearest(a.pos).total_cmp(&nearest(b.pos))) {
            Some(a) => {
                let standoff = a.radius + 130.0;
                let aim = (self.pos.distance(a.pos) < standoff + 200.0).then_some(a.pos);
                (a.pos, standoff, aim)
            }
            None => (nearest_station(s.stations, self.pos).pos, 300.0, None),
        }
    }

    /// Rivals use simple omnidirectional thrusters: push toward a velocity that
    /// parks them `standoff` away from the target, and face what they're aiming at.
    fn steer(&mut self, target: Vec2, standoff: f32, aim: Option<Vec2>, dt: f32) {
        let to = target - self.pos;
        let dist = to.length();
        let n = to.normalize_or_zero();
        let max_speed = self.max_speed();
        let desired = if dist > standoff + 30.0 {
            n * max_speed * ((dist - standoff) / 250.0).min(1.0)
        } else if dist < standoff - 40.0 {
            -n * max_speed * 0.4
        } else {
            Vec2::ZERO
        };
        let correction = desired - self.vel;
        self.vel += correction.clamp_length_max(self.accel() * dt);
        self.thrusting = correction.length() > 40.0;

        let face = match aim {
            Some(p) => p - self.pos,
            None if self.vel.length() > 20.0 => self.vel,
            None => dir(self.angle),
        };
        self.angle = turn_toward(self.angle, face.y.atan2(face.x), self.turn_rate() * dt);
        self.pos += self.vel * dt;
    }

    pub fn draw_exhaust(&self, sprites: &Sprites) {
        if self.thrusting {
            draw_exhaust(self.pos, self.angle, &sprites.rivals[self.name_index].nozzles, SHIP_SCALE * self.scale());
        }
    }

    /// Call between `Sprites::begin_lit` and `end_lit`.
    pub fn draw_hull(&self, sprites: &Sprites) {
        let flash = if self.flash > 0.0 { 0.6 } else { 0.0 };
        sprites.draw(&sprites.rivals[self.name_index], self.pos, self.angle, SHIP_SCALE * self.scale(), flash);
    }

    /// `scanned`: the player's scanner has seen through a pirate's disguise.
    pub fn draw_label(&self, scanned: bool) {
        let hostile = self.shows_hostile();
        let ring = 30.0 * self.scale();
        if hostile {
            draw_circle_lines(self.pos.x, self.pos.y, ring, 1.5, Color::new(1.0, 0.3, 0.25, 0.7));
        }
        let name = format!("{} Lv{}", self.title(), self.upgrades.rating());
        let (label, label_color) = if self.pirate && self.revealed {
            (format!("{name} (pirate)"), Color::new(1.0, 0.35, 0.3, 1.0))
        } else if self.pirate && scanned {
            (format!("{name} (pirate?)"), Color::new(0.8, 0.5, 1.0, 1.0))
        } else if hostile {
            (format!("{name} (hostile)"), Color::new(1.0, 0.45, 0.4, 1.0))
        } else if self.fighting().is_some() {
            (format!("{name} (fighting)"), Color::new(1.0, 0.7, 0.35, 1.0))
        } else {
            (name, Color::new(0.75, 0.75, 0.8, 0.8))
        };
        let w = measure_text(&label, None, 16, 1.0).width;
        draw_text(&label, self.pos.x - w / 2.0, self.pos.y - ring - 4.0, 16.0, label_color);
    }
}
