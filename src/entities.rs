use std::f32::consts::{PI, TAU};

use macroquad::models::{Mesh, Vertex, draw_mesh};
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};

use crate::game::WORLD_HALF;
use crate::contracts::Contract;
use crate::shop::Upgrades;
use crate::sprites::{ASTEROID_VARIANTS, Sprites};

pub const ORE_COUNT: usize = 10;

/// Ordered from most common/cheapest to rarest/most valuable.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Ore {
    Iron,
    Nickel,
    Copper,
    Titanium,
    Silver,
    Cobalt,
    Gold,
    Emerald,
    Iridium,
    Xenite,
}

struct OreInfo {
    name: &'static str,
    price: u32,
    rgb: (u8, u8, u8),
}

const ORE_INFO: [OreInfo; ORE_COUNT] = [
    OreInfo { name: "Iron", price: 6, rgb: (175, 175, 185) },
    OreInfo { name: "Nickel", price: 10, rgb: (180, 188, 118) },
    OreInfo { name: "Copper", price: 15, rgb: (235, 135, 60) },
    OreInfo { name: "Titanium", price: 24, rgb: (70, 205, 190) },
    OreInfo { name: "Silver", price: 35, rgb: (235, 238, 248) },
    OreInfo { name: "Cobalt", price: 50, rgb: (70, 145, 255) },
    OreInfo { name: "Gold", price: 75, rgb: (255, 205, 50) },
    OreInfo { name: "Emerald", price: 110, rgb: (40, 230, 140) },
    OreInfo { name: "Iridium", price: 160, rgb: (205, 95, 255) },
    OreInfo { name: "Xenite", price: 300, rgb: (255, 60, 110) },
];

impl Ore {
    pub const ALL: [Ore; ORE_COUNT] = [
        Ore::Iron,
        Ore::Nickel,
        Ore::Copper,
        Ore::Titanium,
        Ore::Silver,
        Ore::Cobalt,
        Ore::Gold,
        Ore::Emerald,
        Ore::Iridium,
        Ore::Xenite,
    ];

    fn info(self) -> &'static OreInfo {
        &ORE_INFO[self as usize]
    }

    pub fn name(self) -> &'static str {
        self.info().name
    }

    pub fn price(self) -> u32 {
        self.info().price
    }

    pub fn color(self) -> Color {
        let (r, g, b) = self.info().rgb;
        Color::from_rgba(r, g, b, 255)
    }

    /// Counts as a "rare" find for effects and sound.
    pub fn is_rare(self) -> bool {
        self >= Ore::Cobalt
    }

    /// Glow strength; the cheap ores don't glow, rarer ones shine brighter.
    pub fn glow(self) -> f32 {
        (self as usize).saturating_sub(2) as f32 * 0.045
    }

    /// Picks an ore with odds inversely proportional to price. `depth` (0..1, the
    /// danger level) flattens the curve so remote rocks pay much better.
    pub fn roll(depth: f32) -> Ore {
        let exponent = 1.0 - 0.6 * depth.clamp(0.0, 1.0);
        let weights = Ore::ALL.map(|o| (6.0 / o.price() as f32).powf(exponent));
        let total: f32 = weights.iter().sum();
        let mut r = gen_range(0.0, total);
        for (ore, w) in Ore::ALL.into_iter().zip(weights) {
            if r < w {
                return ore;
            }
            r -= w;
        }
        Ore::Iron
    }

    /// Draws this ore's symbol. Every ore has its own silhouette as well as its own
    /// color, so they stay distinguishable even when small.
    pub fn draw_icon(self, pos: Vec2, size: f32, angle: f32) {
        let c = self.color();
        let f = dir(angle);
        let r = vec2(-f.y, f.x);
        let p = |x: f32, y: f32| pos + (f * x + r * y) * size;
        let deg = angle.to_degrees();
        let shine = Color { a: 0.75, ..mix(c, WHITE, 0.7) };
        let dot = |at: Vec2, s: f32, color: Color| draw_circle(at.x, at.y, size * s, color);
        match self {
            Ore::Iron => {
                draw_poly(pos.x, pos.y, 6, size, deg, shade(c, 0.55));
                draw_poly(pos.x, pos.y, 6, size * 0.68, deg, c);
                dot(p(-0.25, -0.25), 0.2, shine);
            }
            Ore::Nickel => {
                draw_poly(pos.x, pos.y, 4, size * 1.05, deg + 45.0, shade(c, 0.55));
                draw_poly(pos.x, pos.y, 4, size * 0.72, deg + 45.0, c);
                dot(p(-0.3, -0.3), 0.18, shine);
            }
            Ore::Copper => {
                dot(pos, 1.0, shade(c, 0.55));
                dot(p(-0.1, -0.1), 0.78, c);
                dot(p(-0.35, -0.3), 0.24, shine);
            }
            Ore::Titanium => {
                draw_poly(pos.x, pos.y, 3, size * 1.2, deg, shade(c, 0.5));
                draw_poly(pos.x, pos.y, 3, size * 0.8, deg, c);
                dot(p(-0.1, -0.2), 0.16, shine);
            }
            Ore::Silver => {
                quad(p(-1.2, 0.6), p(1.2, 0.6), p(0.9, -0.6), p(-0.9, -0.6), shade(c, 0.7));
                quad(p(-0.75, -0.6), p(0.75, -0.6), p(0.6, -0.15), p(-0.6, -0.15), c);
            }
            Ore::Cobalt => {
                let (tip, tail, left, right) = (p(1.35, 0.0), p(-1.35, 0.0), p(0.0, -0.75), p(0.0, 0.75));
                draw_triangle(tip, left, tail, mix(c, WHITE, 0.3));
                draw_triangle(tip, right, tail, shade(c, 0.6));
                outline(&[tip, left, tail, right], (size * 0.12).max(1.0), mix(c, WHITE, 0.55));
            }
            Ore::Gold => {
                let lumps = [(p(-0.45, 0.3), 0.6), (p(0.45, 0.35), 0.55), (p(0.0, -0.35), 0.62)];
                for (at, s) in lumps {
                    dot(at, s, shade(c, 0.6));
                }
                for (at, s) in lumps {
                    dot(at, s * 0.72, c);
                }
                dot(p(-0.15, -0.5), 0.18, shine);
            }
            Ore::Emerald => {
                let rim = [
                    p(1.2, -0.4),
                    p(1.2, 0.4),
                    p(0.8, 0.8),
                    p(-0.8, 0.8),
                    p(-1.2, 0.4),
                    p(-1.2, -0.4),
                    p(-0.8, -0.8),
                    p(0.8, -0.8),
                ];
                for i in 0..rim.len() {
                    draw_triangle(pos, rim[i], rim[(i + 1) % rim.len()], shade(c, 0.6));
                }
                quad(p(-0.65, -0.38), p(0.65, -0.38), p(0.65, 0.38), p(-0.65, 0.38), mix(c, WHITE, 0.25));
            }
            Ore::Iridium => {
                for k in 0..4 {
                    let a = k as f32 * PI / 2.0;
                    let (d, s) = (dir(a), dir(a + PI / 2.0));
                    let at = |v: Vec2| p(v.x, v.y);
                    draw_triangle(at(d * 1.45), at(s * 0.38), at(-s * 0.38), c);
                }
                draw_poly(pos.x, pos.y, 4, size * 0.45, deg + 45.0, mix(c, WHITE, 0.6));
            }
            Ore::Xenite => {
                let star = |offset: f32, scale: f32, color: Color| {
                    let v = |k: f32| {
                        let d = dir(offset + k * TAU / 3.0) * scale;
                        p(d.x, d.y)
                    };
                    draw_triangle(v(0.0), v(1.0), v(2.0), color);
                };
                star(0.0, 1.35, c);
                star(PI, 1.35, c);
                star(0.0, 0.7, mix(c, WHITE, 0.5));
                star(PI, 0.7, mix(c, WHITE, 0.5));
                dot(pos, 0.25, WHITE);
            }
        }
    }
}

/// Units of each ore, indexed by `Ore as usize`.
pub type Cargo = [u32; ORE_COUNT];

pub fn cargo_total(cargo: &Cargo) -> u32 {
    cargo.iter().sum()
}

pub fn cargo_value(cargo: &Cargo) -> u32 {
    Ore::ALL.iter().map(|&o| cargo[o as usize] * o.price()).sum()
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a)
}

pub fn shade(c: Color, factor: f32) -> Color {
    Color::new(c.r * factor, c.g * factor, c.b * factor, c.a)
}

pub fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
    draw_triangle(a, b, c, color);
    draw_triangle(a, c, d, color);
}

pub fn outline(points: &[Vec2], thickness: f32, color: Color) {
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}

/// Soft halo: stacked faint discs, largest first, so it brightens toward the
/// center instead of showing a hard edge.
pub fn draw_glow(pos: Vec2, radius: f32, color: Color, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    for scale in [3.0, 2.5, 2.0, 1.6, 1.25] {
        draw_circle(pos.x, pos.y, radius * scale, Color { a: strength * 0.13, ..color });
    }
}

pub fn dir(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

pub fn turn_toward(current: f32, target: f32, max_step: f32) -> f32 {
    let diff = (target - current + PI).rem_euclid(TAU) - PI;
    current + diff.clamp(-max_step, max_step)
}

/// Keeps something inside the world, reflecting its velocity off the walls.
pub fn bounce(pos: &mut Vec2, vel: &mut Vec2) {
    for (p, v) in [(&mut pos.x, &mut vel.x), (&mut pos.y, &mut vel.y)] {
        if *p < -WORLD_HALF {
            *p = -WORLD_HALF;
            *v = v.abs();
        } else if *p > WORLD_HALF {
            *p = WORLD_HALF;
            *v = -v.abs();
        }
    }
}

/// Engine plumes: a tapered jet from each nozzle (given in sprite units, nose
/// along +x), with a hot narrow core inside a longer, fainter orange flame.
pub fn draw_exhaust(pos: Vec2, angle: f32, nozzles: &[Vec2], scale: f32) {
    let f = dir(angle);
    let side = vec2(-f.y, f.x);
    let t = get_time() as f32;
    for (i, &n) in nozzles.iter().enumerate() {
        let at = pos + (f * n.x + side * n.y) * scale;
        // Smooth flicker (about 0.8 to 1.15); a fresh random length every frame
        // makes the flame strobe and the ship look like it's shaking.
        let phase = i as f32 * 1.7;
        let flicker = 0.975 + 0.1 * (t * 23.0 + phase).sin() + 0.075 * (t * 37.0 + phase * 1.6).sin();
        let flame = (Color::new(1.0, 0.55, 0.2, 0.55), Color::new(1.0, 0.3, 0.05, 0.0));
        let core = (Color::new(1.0, 0.95, 0.85, 0.95), Color::new(1.0, 0.75, 0.4, 0.0));
        plume(at, -f, 18.0 * scale * flicker, 1.3 * scale, flame);
        plume(at, -f, 8.0 * scale * flicker, 0.6 * scale, core);
    }
}

/// A flame tapering from `width` at `start` to a point `length` along `dir`,
/// with its color fading from the base color to the tip color.
fn plume(start: Vec2, dir: Vec2, length: f32, width: f32, (base, tip): (Color, Color)) {
    let side = vec2(-dir.y, dir.x) * width;
    let mid = start + dir * length * 0.35;
    let end = start + dir * length;
    let midc = mix(base, tip, 0.35);
    let midc = Color { a: base.a + (tip.a - base.a) * 0.35, ..midc };
    let v = |p: Vec2, c: Color| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c);
    draw_mesh(&Mesh {
        vertices: vec![
            v(start + side, base),
            v(start - side, base),
            v(mid + side * 1.15, midc),
            v(mid - side * 1.15, midc),
            v(end, tip),
        ],
        indices: vec![0, 1, 2, 1, 3, 2, 2, 3, 4],
        texture: None,
    });
}

#[derive(Serialize, Deserialize)]
pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub hull: f32,
    pub fuel: f32,
    pub cargo: Cargo,
    pub credits: u32,
    pub upgrades: Upgrades,
    /// Salvage from pirates and contracts; buys hulls and special gear.
    #[serde(default)]
    pub parts: u32,
    #[serde(default)]
    pub contracts: Vec<Contract>,
    #[serde(default)]
    pub shield: f32,
    /// Seconds until the shield starts recharging after a hit.
    #[serde(skip)]
    pub shield_delay: f32,
    #[serde(skip)]
    pub missile_cooldown: f32,
    #[serde(skip)]
    pub boosting: bool,
    #[serde(skip)]
    pub fire_cooldown: f32,
    #[serde(skip)]
    pub thrusting: bool,
    /// Seconds of immunity to collision damage left (also used for the respawn blink).
    #[serde(skip)]
    pub invuln: f32,
}

impl Player {
    pub const COLOR: Color = Color::new(0.35, 0.86, 0.43, 1.0);
    /// Collision radius against rocks and bullets.
    pub const HIT_RADIUS: f32 = 13.0;

    pub fn new(pos: Vec2) -> Self {
        let upgrades = Upgrades::default();
        Self {
            pos,
            vel: Vec2::ZERO,
            angle: PI / 2.0,
            hull: upgrades.max_hull(),
            fuel: upgrades.max_fuel(),
            cargo: [0; ORE_COUNT],
            credits: 50,
            upgrades,
            parts: 0,
            contracts: Vec::new(),
            shield: 0.0,
            shield_delay: 0.0,
            missile_cooldown: 0.0,
            boosting: false,
            fire_cooldown: 0.0,
            thrusting: false,
            invuln: 0.0,
        }
    }

    pub fn cargo_full(&self) -> bool {
        cargo_total(&self.cargo) >= self.upgrades.cargo_capacity()
    }

    /// Takes a hit: the shield soaks what it can and the hull takes the rest.
    pub fn damage(&mut self, amount: f32) {
        let soaked = amount.min(self.shield);
        self.shield -= soaked;
        self.hull -= amount - soaked;
        self.shield_delay = 3.0;
    }
}

#[derive(Serialize, Deserialize)]
pub struct Asteroid {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub hp: f32,
    /// Hidden makeup: the ores this rock yields with relative weights. Fragments
    /// inherit it, so a rock that gave up gold may well give more.
    pub ores: Vec<(Ore, f32)>,
    /// Seconds before it can collide with other rocks; stops fresh fragments from
    /// immediately smashing into each other in a chain reaction.
    pub fresh: f32,
    #[serde(skip)]
    pub flash: f32,
    angle: f32,
    spin: f32,
    /// Which of the generated rock sprites this one wears.
    #[serde(default = "random_variant")]
    variant: usize,
}

fn random_variant() -> usize {
    gen_range(0, ASTEROID_VARIANTS)
}

impl Asteroid {
    /// Pieces smaller than this crumble instead of splitting.
    pub const MIN_RADIUS: f32 = 14.0;

    pub fn new(pos: Vec2, radius: f32, vel: Vec2, ores: Vec<(Ore, f32)>) -> Self {
        Self {
            pos,
            vel,
            radius,
            hp: radius,
            ores,
            fresh: 0.0,
            flash: 0.0,
            angle: gen_range(0.0, TAU),
            spin: gen_range(-0.6, 0.6),
            variant: random_variant(),
        }
    }

    /// Relative to a ship's ~1: a small fragment is about as heavy as a ship, the
    /// biggest rocks around thirty times heavier.
    pub fn mass(radius: f32) -> f32 {
        (radius / 15.0).powi(2)
    }

    /// A random mix of one to three ores; the first dominates.
    pub fn roll_composition(depth: f32) -> Vec<(Ore, f32)> {
        (0..gen_range(1, 4))
            .map(|i| (Ore::roll(depth), if i == 0 { 1.0 } else { gen_range(0.15, 0.5) }))
            .collect()
    }

    pub fn roll_ore(&self) -> Ore {
        let total: f32 = self.ores.iter().map(|(_, w)| w).sum();
        let mut r = gen_range(0.0, total);
        for &(ore, w) in &self.ores {
            if r < w {
                return ore;
            }
            r -= w;
        }
        self.ores.first().map_or(Ore::Iron, |&(o, _)| o)
    }

    pub fn update(&mut self, dt: f32) {
        self.pos += self.vel * dt;
        self.angle += self.spin * dt;
        self.flash = (self.flash - dt).max(0.0);
        self.fresh = (self.fresh - dt).max(0.0);
    }

    /// Every rock looks alike apart from size and shape; what's inside is a surprise.
    /// Call between `Sprites::begin_lit` and `end_lit`.
    pub fn draw(&self, sprites: &Sprites) {
        let flash = if self.flash > 0.0 { 0.35 } else { 0.0 };
        sprites.draw(&sprites.asteroids[self.variant % ASTEROID_VARIANTS], self.pos, self.angle, self.radius, flash);
    }
}

#[derive(Serialize, Deserialize)]
pub struct Pickup {
    pub pos: Vec2,
    pub vel: Vec2,
    pub ore: Ore,
    pub age: f32,
}

impl Pickup {
    pub const LIFETIME: f32 = 40.0;

    pub fn new(pos: Vec2, vel: Vec2, ore: Ore) -> Self {
        Self { pos, vel, ore, age: 0.0 }
    }

    pub fn draw(&self) {
        // Blink during the last few seconds before it evaporates.
        if self.age > Self::LIFETIME - 6.0 && (self.age * 8.0) as i32 % 2 == 0 {
            return;
        }
        let c = self.ore.color();
        let pulse = 0.7 + 0.3 * (self.age * 4.0).sin();
        // Rarer pieces are a little bigger; every piece gets at least a faint halo
        // so it doesn't get lost against rock.
        let size = 5.5 + self.ore as usize as f32 * 0.3;
        draw_glow(self.pos, size, c, self.ore.glow().max(0.2) * 1.4 * pulse);
        self.ore.draw_icon(self.pos, size, self.age * 1.5);
        if self.ore >= Ore::Iridium {
            let twinkle = ((self.age * 3.0).sin() * 0.5 + 0.5) * 0.8;
            let len = size * 2.2;
            let w = Color { a: twinkle, ..WHITE };
            draw_line(self.pos.x - len, self.pos.y, self.pos.x + len, self.pos.y, 1.0, w);
            draw_line(self.pos.x, self.pos.y - len, self.pos.x, self.pos.y + len, 1.0, w);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Player,
    Rival(u32),
}

pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub damage: f32,
    pub owner: Owner,
    /// A homing missile rather than a laser bolt.
    pub seeking: bool,
}

impl Bullet {
    pub fn draw(&self) {
        if self.seeking {
            let back = self.pos - self.vel.normalize_or_zero() * 12.0;
            draw_line(self.pos.x, self.pos.y, back.x, back.y, 4.0, Color::from_rgba(230, 230, 240, 255));
            draw_circle(back.x, back.y, 3.0 + gen_range(0.0, 1.5), Color::from_rgba(255, 170, 60, 220));
            return;
        }
        let color = match self.owner {
            Owner::Player => Color::from_rgba(140, 255, 150, 255),
            Owner::Rival(_) => Color::from_rgba(255, 110, 90, 255),
        };
        let tail = self.pos - self.vel.normalize_or_zero() * 10.0;
        draw_line(self.pos.x, self.pos.y, tail.x, tail.y, 2.5, color);
    }
}

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    max_life: f32,
    size: f32,
    color: Color,
}

impl Particle {
    pub fn new(pos: Vec2, vel: Vec2, life: f32, size: f32, color: Color) -> Self {
        Self { pos, vel, life, max_life: life, size, color }
    }

    pub fn draw(&self) {
        let t = (self.life / self.max_life).clamp(0.0, 1.0);
        let c = Color { a: self.color.a * t, ..self.color };
        draw_circle(self.pos.x, self.pos.y, self.size * (0.5 + 0.5 * t), c);
    }
}

pub fn burst(out: &mut Vec<Particle>, pos: Vec2, count: usize, speed: f32, life: f32, size: f32, color: Color) {
    for _ in 0..count {
        let vel = dir(gen_range(0.0, TAU)) * gen_range(0.2, 1.0) * speed;
        out.push(Particle::new(pos, vel, life * gen_range(0.5, 1.0), size, color));
    }
}
