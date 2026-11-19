//! Sprites for ships, stations and asteroids, generated procedurally at startup.
//!
//! Each sprite is painted from signed-distance shapes into an albedo image and a
//! height field. The height field becomes a normal map, packed beside the albedo
//! in one texture, and a small shader lights the result from a fixed sun. Because
//! the light is applied at draw time, highlights and shadows stay put as things
//! rotate instead of spinning with the sprite.

use std::f32::consts::{FRAC_PI_2, TAU};

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams, ShaderSource};
use macroquad::prelude::*;

use crate::rival::{COLORS, NAMES};

pub const ASTEROID_VARIANTS: usize = 12;
/// Ships are drawn this much larger than the units they were painted in.
pub const SHIP_SCALE: f32 = 1.35;
/// Likewise for stations; the arm tips reach `STATION_REACH * STATION_SCALE`.
pub const STATION_SCALE: f32 = 1.5;
pub const STATION_REACH: f32 = 69.0;
/// Engine nozzle exits in sprite units (nose along +x), where exhaust plumes start.
pub const MINER_NOZZLES: [Vec2; 2] = [Vec2::new(-13.6, -5.6), Vec2::new(-13.6, 5.6)];

/// Direction toward the sun in world space (y points down): upper left.
const SUN: Vec2 = Vec2::new(-0.6, -0.8);

// highp: positions are world coordinates (up to ±WORLD_HALF), and some drivers run
// mediump as 16-bit floats, which far from the origin snaps sprites to 8px steps.
const VERTEX: &str = r#"#version 100
precision highp float;
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 uv;
varying vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}"#;

/// The vertex color carries per-draw parameters so lit sprites still batch:
/// rg = sun direction in the sprite's own frame, b = hit flash, a = opacity.
/// The right half of the texture holds the normal map: rg = normal, b = glow, a = shine.
const FRAGMENT: &str = r#"#version 100
precision mediump float;
varying vec2 uv;
varying vec4 color;
uniform sampler2D Texture;
void main() {
    vec4 albedo = texture2D(Texture, uv);
    vec4 nm = texture2D(Texture, uv + vec2(0.5, 0.0));
    vec3 n = vec3(nm.rg * 2.0 - 1.0, 0.0);
    n.z = sqrt(max(0.0, 1.0 - dot(n.xy, n.xy)));
    vec3 l = normalize(vec3(color.rg * 2.0 - 1.0, 0.7));
    float diffuse = max(dot(n, l), 0.0);
    float spec = pow(max(dot(n, normalize(l + vec3(0.0, 0.0, 1.0))), 0.0), 28.0) * nm.a;
    vec3 lit = albedo.rgb * (0.14 + 1.05 * diffuse) + vec3(spec) + albedo.rgb * nm.b * 1.6;
    lit = mix(lit, vec3(1.0), color.b);
    gl_FragColor = vec4(lit, albedo.a * color.a);
}"#;

pub struct Sprite {
    texture: Texture2D,
    px: f32,
    /// Width covered when drawn at scale 1, in the units the sprite was painted in.
    span: f32,
    /// Engine nozzle exits (ships only), in painted units with the nose along +x.
    pub nozzles: Vec<Vec2>,
}

impl Sprite {
    fn with_nozzles(self, nozzles: &[Vec2]) -> Self {
        Self { nozzles: nozzles.to_vec(), ..self }
    }
}

pub struct Sprites {
    lit: Material,
    pub asteroids: Vec<Sprite>,
    /// The player's ship, one per `HullClass` in declaration order.
    pub player: Vec<Sprite>,
    /// One per rival, indexed like `rival::NAMES`: a hull design and a paint scheme.
    pub rivals: Vec<Sprite>,
    pub station: Sprite,
}

impl Sprites {
    /// Needs the window's GL context, so call it from inside the main loop's setup.
    pub fn new() -> Self {
        let lit = load_material(
            ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .expect("lighting shader should compile");
        Self {
            lit,
            asteroids: (0..ASTEROID_VARIANTS as u32).map(asteroid).collect(),
            player: {
                let paint = vec3(0.30, 0.85, 0.42);
                vec![miner_ship(), prospector_ship(paint), freighter_ship(paint), raider_ship(paint), hauler_ship(paint)]
            },
            rivals: (0..NAMES.len()).map(rival_ship).collect(),
            station: station(),
        }
    }

    /// Lit sprites must be drawn between `begin_lit` and `end_lit`.
    pub fn begin_lit(&self) {
        gl_use_material(&self.lit);
    }

    pub fn end_lit(&self) {
        gl_use_default_material();
    }

    pub fn draw(&self, sprite: &Sprite, pos: Vec2, angle: f32, scale: f32, flash: f32) {
        let sun = rotate(SUN, -angle).normalize();
        let params = Color::new(sun.x * 0.5 + 0.5, sun.y * 0.5 + 0.5, flash.clamp(0.0, 1.0), 1.0);
        let size = sprite.span * scale;
        draw_texture_ex(
            &sprite.texture,
            pos.x - size / 2.0,
            pos.y - size / 2.0,
            params,
            DrawTextureParams {
                dest_size: Some(vec2(size, size)),
                source: Some(Rect::new(0.0, 0.0, sprite.px, sprite.px)),
                rotation: angle,
                ..Default::default()
            },
        );
    }
}

fn rotate(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

fn rgb8(r: u8, g: u8, b: u8) -> Vec3 {
    vec3(r as f32, g as f32, b as f32) / 255.0
}

// ---- noise -----------------------------------------------------------------

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

/// Smooth value noise in 0..1.
fn noise(p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (i.x as i32, i.y as i32);
    let top = hash(x, y) + (hash(x + 1, y) - hash(x, y)) * u.x;
    let bottom = hash(x, y + 1) + (hash(x + 1, y + 1) - hash(x, y + 1)) * u.x;
    top + (bottom - top) * u.y
}

/// Fractal noise in roughly 0..1.
fn fbm(p: Vec2, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for _ in 0..octaves {
        sum += noise(p * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---- signed distance shapes (negative inside) -----------------------------

fn sd_circle(p: Vec2, c: Vec2, r: f32) -> f32 {
    p.distance(c) - r
}

fn sd_box(p: Vec2, c: Vec2, half: Vec2) -> f32 {
    let q = (p - c).abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

fn sd_ellipse(p: Vec2, c: Vec2, r: Vec2) -> f32 {
    (((p - c) / r).length() - 1.0) * r.min_element()
}

fn sd_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let (pa, ba) = (p - a, b - a);
    (pa - ba * (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0)).length()
}

fn sd_poly(p: Vec2, v: &[Vec2]) -> f32 {
    let mut d = (p - v[0]).length_squared();
    let mut sign = 1.0;
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        let e = v[j] - v[i];
        let w = p - v[i];
        let b = w - e * (w.dot(e) / e.dot(e)).clamp(0.0, 1.0);
        d = d.min(b.length_squared());
        let c = [p.y >= v[i].y, p.y < v[j].y, e.x * w.y > e.y * w.x];
        if c.iter().all(|&x| x) || c.iter().all(|&x| !x) {
            sign = -sign;
        }
        j = i;
    }
    sign * d.sqrt()
}

/// The same polygon reflected across the x axis (ships are symmetric about it).
fn mirrored(v: &[Vec2]) -> Vec<Vec2> {
    v.iter().rev().map(|p| vec2(p.x, -p.y)).collect()
}

// ---- painting --------------------------------------------------------------

#[derive(Clone, Copy)]
struct Surface {
    color: Vec3,
    /// Height of the plateau; the edge falls away to 40% of it over `bevel` units.
    height: f32,
    bevel: f32,
    shine: f32,
    glow: f32,
}

impl Surface {
    fn new(color: Vec3, height: f32, bevel: f32) -> Self {
        Self { color, height, bevel, shine: 0.0, glow: 0.0 }
    }

    fn shine(self, shine: f32) -> Self {
        Self { shine, ..self }
    }

    fn glow(self, glow: f32) -> Self {
        Self { glow, ..self }
    }
}

struct Canvas {
    px: usize,
    /// World units per pixel.
    scale: f32,
    color: Vec<Vec3>,
    alpha: Vec<f32>,
    height: Vec<f32>,
    glow: Vec<f32>,
    shine: Vec<f32>,
}

impl Canvas {
    /// `span` is the width the canvas covers, in the units shapes are given in.
    fn new(px: usize, span: f32) -> Self {
        let n = px * px;
        Self {
            px,
            scale: span / px as f32,
            color: vec![Vec3::ZERO; n],
            alpha: vec![0.0; n],
            height: vec![0.0; n],
            glow: vec![0.0; n],
            shine: vec![0.0; n],
        }
    }

    /// Center of a pixel in shape units, origin at the middle of the canvas.
    fn point(&self, i: usize) -> Vec2 {
        let (x, y) = (i % self.px, i / self.px);
        (vec2(x as f32, y as f32) + 0.5 - self.px as f32 / 2.0) * self.scale
    }

    /// Paints a shape over what's there, antialiased over one pixel.
    fn fill(&mut self, sdf: impl Fn(Vec2) -> f32, surface: impl Fn(Vec2) -> Surface) {
        for i in 0..self.px * self.px {
            let p = self.point(i);
            let d = sdf(p);
            let cover = (0.5 - d / self.scale).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let s = surface(p);
            let h = s.height * (0.4 + 0.6 * smoothstep(0.0, s.bevel.max(1e-4), -d));
            let first = self.alpha[i] == 0.0;
            let t = if first { 1.0 } else { cover };
            self.color[i] = self.color[i].lerp(s.color, t);
            self.height[i] += (h - self.height[i]) * t;
            self.glow[i] += (s.glow - self.glow[i]) * t;
            self.shine[i] += (s.shine - self.shine[i]) * t;
            self.alpha[i] = cover + self.alpha[i] * (1.0 - cover);
        }
    }

    /// Cuts a groove along the zero set of `dist` (an unsigned distance), e.g. panel seams.
    fn etch(&mut self, dist: impl Fn(Vec2) -> f32, width: f32, depth: f32, darken: f32) {
        for i in 0..self.px * self.px {
            if self.alpha[i] == 0.0 {
                continue;
            }
            let t = 1.0 - smoothstep(0.0, width, dist(self.point(i)));
            if t > 0.0 {
                self.height[i] -= depth * t;
                self.color[i] *= 1.0 - darken * t;
            }
        }
    }

    /// Normal map from the height field, packed beside the albedo in one texture.
    fn bake(&self) -> Sprite {
        let px = self.px;
        let at = |x: usize, y: usize| self.height[y.min(px - 1) * px + x.min(px - 1)];
        let mut bytes = vec![0u8; px * 2 * px * 4];
        let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        for y in 0..px {
            for x in 0..px {
                let i = y * px + x;
                // Transparent pixels borrow a neighbor's color so filtering doesn't darken edges.
                let mut color = self.color[i];
                if self.alpha[i] == 0.0 {
                    let neighbors = [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))];
                    if let Some(&(nx, ny)) =
                        neighbors.iter().find(|&&(nx, ny)| nx < px && ny < px && self.alpha[ny * px + nx] > 0.0)
                    {
                        color = self.color[ny * px + nx];
                    }
                }
                let o = (y * px * 2 + x) * 4;
                bytes[o..o + 4].copy_from_slice(&[to8(color.x), to8(color.y), to8(color.z), to8(self.alpha[i])]);

                let dx = (at(x + 1, y) - at(x.saturating_sub(1), y)) / (2.0 * self.scale);
                let dy = (at(x, y + 1) - at(x, y.saturating_sub(1))) / (2.0 * self.scale);
                let n = vec3(-dx, -dy, 1.0).normalize();
                let o = (y * px * 2 + px + x) * 4;
                let (glow, shine) = if self.alpha[i] > 0.0 { (self.glow[i], self.shine[i]) } else { (0.0, 0.0) };
                bytes[o..o + 4].copy_from_slice(&[to8(n.x * 0.5 + 0.5), to8(n.y * 0.5 + 0.5), to8(glow), to8(shine)]);
            }
        }
        let texture = Texture2D::from_rgba8((px * 2) as u16, px as u16, &bytes);
        texture.set_filter(FilterMode::Linear);
        Sprite { texture, px: px as f32, span: self.scale * px as f32, nozzles: Vec::new() }
    }
}

// ---- asteroids -------------------------------------------------------------

/// A rock of radius ~1 (drawn scaled by the asteroid's radius): lumpy outline,
/// domed body, mottled surface and a scatter of rimmed craters.
fn asteroid(seed: u32) -> Sprite {
    let mut c = Canvas::new(144, 2.6);
    let s = seed as f32 * 31.7;
    let edge = move |a: f32| 0.95 + 0.36 * (fbm(vec2(a.cos(), a.sin()) * 1.4 + s, 4) - 0.5);
    let craters: Vec<(Vec2, f32, f32)> = (0..5)
        .map(|k| {
            let k = k as f32 + s;
            let at = vec2(hash(k as i32, 1) - 0.5, hash(k as i32, 2) - 0.5) * 1.3;
            (at, 0.06 + 0.2 * hash(k as i32, 3).powi(2), 0.06 + 0.1 * hash(k as i32, 4))
        })
        .collect();
    c.fill(
        |p| p.length() - edge(p.y.atan2(p.x)),
        |p| {
            let e = edge(p.y.atan2(p.x));
            let dome = (1.0 - (p.length() / e).powi(2)).max(0.0).sqrt();
            let mut h = 0.45 * dome + 0.16 * fbm(p * 3.0 + s, 5) + 0.04 * fbm(p * 14.0 + s, 3);
            let mut shade = 0.72 + 0.55 * fbm(p * 2.2 + s + 9.0, 4);
            for &(at, r, depth) in &craters {
                let d = p.distance(at) / r;
                if d < 1.0 {
                    h -= depth * (1.0 - d * d);
                    shade *= 0.88;
                } else {
                    h += depth * 0.22 * (-((d - 1.0) / 0.3).powi(2)).exp();
                }
            }
            let tint = vec3(0.47, 0.44, 0.40).lerp(vec3(0.50, 0.42, 0.36), fbm(p * 1.3 + s + 4.0, 3));
            Surface::new(tint * shade, h, 0.04).shine(0.06)
        },
    );
    c.bake()
}

// ---- ships -----------------------------------------------------------------

const HULL_LIGHT: Vec3 = Vec3::new(0.70, 0.72, 0.75);
const HULL_MID: Vec3 = Vec3::new(0.52, 0.54, 0.58);
const HULL_DARK: Vec3 = Vec3::new(0.30, 0.31, 0.35);
const GLASS: Vec3 = Vec3::new(0.06, 0.11, 0.17);
const ENGINE_GLOW: Vec3 = Vec3::new(1.0, 0.62, 0.28);

/// The player's ship: a sleek miner with swept wings, twin nacelles and green trim. Nose points +x.
fn miner_ship() -> Sprite {
    let accent = vec3(0.30, 0.85, 0.42);
    let mut c = Canvas::new(128, 44.0);
    let wing = [vec2(-1.0, -4.0), vec2(-10.0, -14.5), vec2(-14.0, -14.5), vec2(-11.5, -4.0)];
    for w in [wing.to_vec(), mirrored(&wing)] {
        let lead = (w[0], w[1]);
        c.fill(|p| sd_poly(p, &w), |p| {
            // Accent stripe along the wing's leading edge.
            let color = if sd_segment(p, lead.0, lead.1) < 1.6 { accent } else { HULL_MID };
            Surface::new(color, 0.9, 1.4).shine(0.35)
        });
    }
    for side in [-1.0, 1.0] {
        let center = vec2(-8.5, 5.6 * side);
        c.fill(|p| sd_box(p, center, vec2(4.5, 1.7)) - 0.4, |_| Surface::new(HULL_DARK, 1.5, 1.0).shine(0.5));
        c.fill(|p| sd_box(p, center + vec2(-4.6, 0.0), vec2(0.5, 1.2)), |_| Surface::new(ENGINE_GLOW, 1.2, 0.3).glow(1.0));
        // Wingtip navigation light: red to port, green to starboard.
        let light = if side < 0.0 { vec3(1.0, 0.25, 0.2) } else { vec3(0.3, 1.0, 0.4) };
        c.fill(|p| sd_circle(p, vec2(-12.5, 14.0 * side), 0.8), |_| Surface::new(light, 1.0, 0.4).glow(1.0));
    }
    let body = [vec2(17.0, 0.0), vec2(10.0, -3.0), vec2(-6.0, -4.3), vec2(-12.5, -3.0), vec2(-12.5, 3.0), vec2(-6.0, 4.3), vec2(10.0, 3.0)];
    c.fill(|p| sd_poly(p, &body), |p| {
        let color = if (4.5..6.5).contains(&p.x) { accent } else { HULL_LIGHT };
        Surface::new(color, 2.2, 3.0).shine(0.45)
    });
    c.etch(|p| (p.x - 1.0).abs().max(sd_poly(p, &body).max(0.0)), 0.35, 0.25, 0.35);
    c.etch(|p| (p.x + 5.0).abs().max(sd_poly(p, &body).max(0.0)), 0.35, 0.25, 0.35);
    c.etch(|p| sd_segment(p, vec2(-12.0, 0.0), vec2(3.0, 0.0)), 0.3, 0.2, 0.3);
    for side in [-1.0, 1.0] {
        c.fill(|p| sd_box(p, vec2(-9.0, 1.6 * side), vec2(1.2, 0.6)), |_| Surface::new(HULL_DARK, 2.6, 0.3).shine(0.3));
    }
    canopy(&mut c, vec2(8.5, 0.0), vec2(3.8, 1.9), 2.2);
    c.bake().with_nozzles(&MINER_NOZZLES)
}

/// Glass bubble canopy sitting on a hull of the given height.
fn canopy(c: &mut Canvas, at: Vec2, r: Vec2, base: f32) {
    c.fill(|p| sd_ellipse(p, at, r), |p| {
        let dome = (1.0 - ((p - at) / r).length_squared()).max(0.0).sqrt();
        Surface::new(GLASS, base + dome, 0.3).shine(1.0).glow(0.12)
    });
}

/// A glowing engine nozzle exit (a short box at the rear).
fn nozzle(c: &mut Canvas, at: Vec2, half: Vec2) {
    c.fill(|p| sd_box(p, at, half), |_| Surface::new(ENGINE_GLOW, 1.3, 0.3).glow(1.0));
}

/// Each rival gets one of several hull designs in its own paint. Pirates use
/// the same designs and paints as miners, so they can't be spotted early.
fn rival_ship(i: usize) -> Sprite {
    let (r, g, b) = COLORS[i % COLORS.len()];
    let paint = rgb8(r, g, b);
    match i % 5 {
        0 => hauler_ship(paint),
        1 => prospector_ship(paint),
        2 => tug_ship(paint),
        3 => freighter_ship(paint),
        _ => raider_ship(paint),
    }
}

/// Rival haulers: a boxy cab with two cargo pods on struts, in the rival's paint. Nose points +x.
fn hauler_ship(paint: Vec3) -> Sprite {
    let mut c = Canvas::new(128, 44.0);
    for side in [-1.0, 1.0] {
        c.fill(|p| sd_box(p, vec2(-1.0, 4.8 * side), vec2(2.0, 3.5)), |_| Surface::new(HULL_DARK, 1.0, 0.5).shine(0.3));
        let pod = vec2(-2.0, 9.0 * side);
        c.fill(|p| sd_box(p, pod, vec2(8.0, 2.6)) - 0.8, |p| {
            let stripe = (p.x - pod.x).abs() > 5.0;
            Surface::new(if stripe { paint } else { HULL_MID }, 1.7, 1.2).shine(0.3)
        });
        c.etch(|p| ((p.x - pod.x).abs() - 2.0).abs().max(sd_box(p, pod, vec2(8.0, 2.6)).max(0.0)), 0.3, 0.3, 0.3);
        nozzle(&mut c, vec2(-12.6, 3.0 * side), vec2(0.6, 1.4));
    }
    let cab = [vec2(13.0, -2.6), vec2(13.0, 2.6), vec2(9.0, 5.0), vec2(-12.0, 5.0), vec2(-12.0, -5.0), vec2(9.0, -5.0)];
    c.fill(|p| sd_poly(p, &cab), |p| {
        let color = if p.x > 6.0 { paint } else { HULL_LIGHT };
        Surface::new(color, 2.3, 2.5).shine(0.35)
    });
    for x in [-6.0, 0.0] {
        c.etch(move |p| (p.x - x).abs().max(sd_poly(p, &cab).max(0.0)), 0.35, 0.3, 0.35);
    }
    c.fill(|p| sd_box(p, vec2(-5.0, 0.0), vec2(3.0, 2.0)), |_| Surface::new(HULL_MID, 2.8, 0.6).shine(0.4));
    c.fill(|p| sd_box(p, vec2(10.6, 0.0), vec2(0.9, 2.4)), |_| Surface::new(GLASS, 2.8, 0.3).shine(1.0).glow(0.15));
    c.bake().with_nozzles(&[vec2(-13.2, -3.0), vec2(-13.2, 3.0)])
}

/// A long, narrow prospector with a ridged drill nose and outrigger pontoons.
fn prospector_ship(paint: Vec3) -> Sprite {
    let mut c = Canvas::new(128, 44.0);
    for side in [-1.0, 1.0] {
        c.fill(|p| sd_box(p, vec2(-4.0, 5.0 * side), vec2(1.0, 2.6)), |_| Surface::new(HULL_DARK, 0.9, 0.4).shine(0.3));
        let pontoon = vec2(-4.0, 8.6 * side);
        c.fill(|p| sd_box(p, pontoon, vec2(7.5, 1.4)) - 0.4, |_| Surface::new(paint, 1.4, 1.0).shine(0.35));
        c.etch(move |p| sd_segment(p, pontoon - vec2(7.0, 0.0), pontoon + vec2(7.0, 0.0)), 0.25, 0.2, 0.3);
    }
    let drill = [vec2(21.5, 0.0), vec2(15.0, -2.8), vec2(15.0, 2.8)];
    c.fill(|p| sd_poly(p, &drill), |_| Surface::new(HULL_DARK, 1.8, 2.0).shine(0.7));
    for k in 0..4 {
        let x = 15.8 + k as f32 * 1.4;
        c.etch(move |p| sd_segment(p, vec2(x, -2.6), vec2(x + 1.2, 2.6)), 0.2, 0.25, 0.35);
    }
    let body = [vec2(15.5, 0.0), vec2(12.0, -2.8), vec2(-11.0, -3.2), vec2(-14.0, -2.2), vec2(-14.0, 2.2), vec2(-11.0, 3.2), vec2(12.0, 2.8)];
    c.fill(|p| sd_poly(p, &body), |p| {
        let color = if (-9.0..-6.0).contains(&p.x) { paint } else { HULL_LIGHT };
        Surface::new(color, 2.1, 2.2).shine(0.4)
    });
    for x in [2.0, -3.5] {
        c.etch(move |p| (p.x - x).abs().max(sd_poly(p, &body).max(0.0)), 0.3, 0.25, 0.35);
    }
    canopy(&mut c, vec2(8.5, 0.0), vec2(2.8, 1.5), 2.1);
    nozzle(&mut c, vec2(-14.6, 0.0), vec2(0.6, 1.8));
    c.bake().with_nozzles(&[vec2(-15.2, 0.0)])
}

/// A stubby tug: round cab, four thruster pods and a push bumper on the nose.
fn tug_ship(paint: Vec3) -> Sprite {
    let mut c = Canvas::new(128, 44.0);
    for (x, y) in [(5.5, -6.5), (5.5, 6.5), (-6.0, -6.5), (-6.0, 6.5)] {
        let pod = vec2(x, y);
        c.fill(|p| sd_box(p, pod * 0.55, vec2(2.2, 1.0)), |_| Surface::new(HULL_DARK, 1.0, 0.4).shine(0.3));
        c.fill(|p| sd_circle(p, pod, 2.7), |_| Surface::new(HULL_MID, 1.8, 1.6).shine(0.5));
        c.etch(move |p| (p.distance(pod) - 1.6).abs(), 0.3, 0.3, 0.35);
    }
    for y in [-6.5, 6.5] {
        nozzle(&mut c, vec2(-9.0, y), vec2(0.6, 1.3));
    }
    c.fill(|p| sd_box(p, vec2(9.0, 0.0), vec2(1.3, 6.5)) - 0.4, |p| {
        // Hazard striping on the push bumper.
        let stripe = (p.y * 0.8).rem_euclid(2.0) < 1.0;
        Surface::new(if stripe { paint } else { HULL_DARK }, 1.6, 0.8).shine(0.3)
    });
    c.fill(|p| sd_poly(p, &octagon(7.0)), |p| {
        let color = if p.length() > 5.6 { paint } else { HULL_LIGHT };
        Surface::new(color, 2.5, 3.0).shine(0.4)
    });
    canopy(&mut c, vec2(1.5, 0.0), vec2(2.6, 2.6), 2.5);
    c.bake().with_nozzles(&[vec2(-9.6, -6.5), vec2(-9.6, 6.5)])
}

/// A long freighter: a spine carrying container blocks, bridge up front.
fn freighter_ship(paint: Vec3) -> Sprite {
    let mut c = Canvas::new(128, 44.0);
    c.fill(|p| sd_box(p, vec2(-1.0, 0.0), vec2(14.0, 1.4)), |_| Surface::new(HULL_DARK, 1.0, 0.5).shine(0.4));
    for (k, x) in [-8.5f32, -1.5, 5.5].into_iter().enumerate() {
        let block = vec2(x, 0.0);
        let color = if k % 2 == 0 { paint } else { HULL_MID };
        c.fill(|p| sd_box(p, block, vec2(3.0, 5.0)) - 0.3, |_| Surface::new(color, 1.9, 0.9).shine(0.3));
        c.etch(move |p| p.y.abs().max(sd_box(p, block, vec2(3.0, 5.0))), 0.25, 0.25, 0.35);
        for y in [-3.0, 3.0] {
            c.etch(move |p| (p.y - y).abs().max(sd_box(p, block, vec2(3.0, 5.0))), 0.2, 0.15, 0.2);
        }
    }
    c.fill(|p| sd_box(p, vec2(12.5, 0.0), vec2(2.8, 3.2)) - 0.6, |_| Surface::new(HULL_LIGHT, 2.6, 1.6).shine(0.4));
    c.fill(|p| sd_box(p, vec2(14.6, 0.0), vec2(0.6, 2.2)), |_| Surface::new(GLASS, 2.9, 0.3).shine(1.0).glow(0.15));
    c.fill(|p| sd_box(p, vec2(-15.0, 0.0), vec2(2.0, 3.6)) - 0.4, |_| Surface::new(HULL_DARK, 2.0, 1.2).shine(0.5));
    for y in [-2.0, 2.0] {
        nozzle(&mut c, vec2(-17.3, y), vec2(0.5, 1.1));
    }
    c.bake().with_nozzles(&[vec2(-17.8, -2.0), vec2(-17.8, 2.0)])
}

/// A raider: a sharp delta wing with paint along the leading edges.
fn raider_ship(paint: Vec3) -> Sprite {
    let mut c = Canvas::new(128, 44.0);
    let wing = [vec2(15.0, 0.0), vec2(-10.0, -11.5), vec2(-7.0, -3.0), vec2(-7.0, 3.0), vec2(-10.0, 11.5)];
    c.fill(|p| sd_poly(p, &wing), |p| {
        let lead = sd_segment(p, wing[0], wing[1]).min(sd_segment(p, wing[0], wing[4]));
        Surface::new(if lead < 1.6 { paint } else { HULL_MID }, 1.0, 2.0).shine(0.45)
    });
    for side in [-1.0f32, 1.0] {
        c.etch(move |p| sd_segment(p, vec2(4.0, 3.0 * side), vec2(-8.0, 9.5 * side)), 0.25, 0.25, 0.35);
    }
    c.fill(|p| sd_box(p, vec2(-1.0, 0.0), vec2(10.0, 2.0)) - 0.6, |_| Surface::new(HULL_LIGHT, 2.2, 2.0).shine(0.45));
    canopy(&mut c, vec2(4.0, 0.0), vec2(3.0, 1.4), 2.2);
    nozzle(&mut c, vec2(-11.6, 0.0), vec2(0.6, 1.6));
    c.bake().with_nozzles(&[vec2(-12.2, 0.0)])
}

// ---- station ---------------------------------------------------------------

/// Hub with four truss arms carrying solar arrays and lit habitat pods.
/// Units are world units; the blinking beacons are drawn separately on top.
fn station() -> Sprite {
    let mut c = Canvas::new(384, 150.0);
    let solar = vec3(0.10, 0.17, 0.36);
    let frame = vec3(0.62, 0.64, 0.68);
    let window = vec3(1.0, 0.85, 0.55);
    for k in 0..4 {
        let turn = k as f32 * FRAC_PI_2;
        // Work in the arm's frame: the arm runs along +x.
        let local = move |p: Vec2| rotate(p, -turn);
        for side in [-1.0, 1.0] {
            let panel = vec2(39.0, 10.5 * side);
            c.fill(|p| sd_box(local(p), panel, vec2(15.0, 5.5)), |p| {
                // Solar cells: a grid of seams over the blue.
                let q = local(p) - panel;
                let seam = (q.x.rem_euclid(3.0) - 1.5).abs() > 1.3 || (q.y.rem_euclid(3.6) - 1.8).abs() > 1.6;
                Surface::new(if seam { frame } else { solar }, 0.5, 0.4).shine(0.8)
            });
        }
        for side in [-1.0, 1.0] {
            c.fill(|p| sd_box(local(p), vec2(40.0, 2.6 * side), vec2(20.0, 0.55)), |_| Surface::new(frame, 1.2, 0.4).shine(0.5));
        }
        for i in 0..7 {
            let x = 22.0 + i as f32 * 6.0;
            c.fill(
                |p| sd_segment(local(p), vec2(x, -2.6), vec2(x + 6.0, 2.6)) - 0.35,
                |_| Surface::new(frame * 0.8, 1.0, 0.3).shine(0.4),
            );
        }
        c.fill(|p| sd_box(local(p), vec2(62.0, 0.0), vec2(5.0, 7.0)) - 1.5, |_| Surface::new(HULL_LIGHT, 3.0, 2.5).shine(0.4));
        for i in 0..4 {
            let at = vec2(62.0, -4.5 + i as f32 * 3.0);
            c.fill(|p| sd_box(local(p), at, vec2(1.6, 0.6)), |_| Surface::new(window, 3.2, 0.2).glow(1.0));
        }
    }
    c.fill(|p| sd_poly(p, &octagon(25.0)), |_| Surface::new(HULL_LIGHT, 4.0, 7.0).shine(0.4));
    c.etch(|p| (p.length() - 18.0).abs(), 0.4, 0.3, 0.3);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0 + TAU / 16.0;
        c.etch(move |p| sd_segment(p, rotate(vec2(18.0, 0.0), a), rotate(vec2(25.0, 0.0), a)), 0.35, 0.3, 0.3);
    }
    for i in 0..16 {
        let at = rotate(vec2(21.5, 0.0), i as f32 * TAU / 16.0);
        c.fill(|p| sd_circle(p, at, 0.9), |_| Surface::new(window, 4.2, 0.2).glow(1.0));
    }
    c.fill(|p| sd_circle(p, Vec2::ZERO, 9.0), |p| {
        let rim = smoothstep(6.5, 9.0, p.length());
        Surface::new(HULL_DARK.lerp(window, rim * 0.4), 3.0, 1.0).glow(rim * 0.6).shine(0.3)
    });
    c.bake()
}

fn octagon(r: f32) -> [Vec2; 8] {
    std::array::from_fn(|i| rotate(vec2(r, 0.0), i as f32 * TAU / 8.0 + TAU / 16.0))
}
