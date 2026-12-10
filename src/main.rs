// No console window behind the game on Windows (debug builds keep it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod contracts;
mod entities;
mod game;
mod hud;
mod rival;
mod save;
mod shop;
mod sprites;
mod starfield;

use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Xenite Rush".to_owned(),
        window_width: 1280,
        window_height: 800,
        window_resizable: true,
        sample_count: 4,
        platform: miniquad::conf::Platform {
            // Native Wayland paces frames properly; under XWayland, frames on a 60 Hz
            // monitor stutter when another monitor runs at a different refresh rate.
            linux_backend: miniquad::conf::LinuxBackend::WaylandWithX11Fallback,
            ..Default::default()
        },
        icon: Some(window_icon()),
        ..Default::default()
    }
}

/// The window/taskbar icon, from PNGs rendered out of packaging/xenite-rush.svg.
fn window_icon() -> miniquad::conf::Icon {
    fn rgba<const N: usize>(png: &[u8]) -> [u8; N] {
        let img = Image::from_file_with_format(png, Some(ImageFormat::Png)).expect("embedded icon is a valid PNG");
        img.bytes.try_into().expect("embedded icon has the right size")
    }
    miniquad::conf::Icon {
        small: rgba(include_bytes!("../packaging/icon-16.png")),
        medium: rgba(include_bytes!("../packaging/icon-32.png")),
        big: rgba(include_bytes!("../packaging/icon-64.png")),
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    rand::srand(seed);

    let mut audio = audio::Audio::load();
    let sprites = sprites::Sprites::new();
    let mut game = game::Game::new();
    let mut smooth_dt = 1.0 / 60.0;
    loop {
        // Frames reach the screen at a steady refresh rate, but the measured frame
        // time wobbles by a millisecond or so around it. Stepping by the raw value
        // makes everything visibly jitter, so step by a running average instead,
        // falling back to the raw time for real hitches or a change of refresh rate.
        let raw_dt = get_frame_time();
        if (raw_dt - smooth_dt).abs() < smooth_dt * 0.2 {
            smooth_dt += (raw_dt - smooth_dt) * 0.05;
        } else {
            smooth_dt = raw_dt;
        }
        // Clamp the step so a hitch (window drag, etc.) doesn't teleport things through rocks.
        let dt = smooth_dt.min(1.0 / 30.0);
        let started = std::time::Instant::now();
        game.update(dt);

        if !game.muted {
            for &(sfx, volume) in &game.sounds {
                audio.play(sfx, volume);
            }
        }
        game.sounds.clear();
        let flying = matches!(game.mode, game::Mode::Flying) && game.overlay.is_none();
        audio.set_thrust(flying && game.player.thrusting && !game.muted);

        game.draw(&sprites);
        game.cpu_ms = started.elapsed().as_secs_f32() * 1000.0;
        if game.quit {
            break;
        }
        next_frame().await;
    }
}
