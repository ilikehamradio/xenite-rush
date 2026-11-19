use macroquad::prelude::*;
use macroquad::rand::gen_range;

/// The star pattern repeats every TILE pixels, so it scrolls forever without storing more stars.
const TILE: f32 = 1024.0;

struct Star {
    pos: Vec2,
    /// Parallax factor: 0 is infinitely far, 1 moves with the world.
    depth: f32,
    size: f32,
    brightness: f32,
}

pub struct Starfield {
    stars: Vec<Star>,
}

impl Starfield {
    pub fn new() -> Self {
        let stars = (0..350)
            .map(|_| {
                let depth = gen_range(0.05, 0.5);
                Star {
                    pos: vec2(gen_range(0.0, TILE), gen_range(0.0, TILE)),
                    depth,
                    size: if depth > 0.35 { 2.0 } else { 1.0 },
                    brightness: gen_range(0.3, 0.6) + depth,
                }
            })
            .collect();
        Self { stars }
    }

    /// Draws in screen space; call before switching to the world camera.
    pub fn draw(&self, camera: Vec2) {
        let (w, h) = (screen_width(), screen_height());
        let tiles_x = (w / TILE).ceil() as i32;
        let tiles_y = (h / TILE).ceil() as i32;
        for s in &self.stars {
            let shifted = s.pos - camera * s.depth;
            let base = vec2(shifted.x.rem_euclid(TILE), shifted.y.rem_euclid(TILE));
            let b = s.brightness.min(1.0);
            let color = Color::new(b * 0.9, b * 0.95, b, 1.0);
            for tx in 0..=tiles_x {
                for ty in 0..=tiles_y {
                    let p = base + vec2(tx as f32, ty as f32) * TILE;
                    if p.x < w && p.y < h {
                        draw_rectangle(p.x, p.y, s.size, s.size, color);
                    }
                }
            }
        }
    }
}
