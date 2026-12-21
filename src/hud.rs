use macroquad::prelude::*;

use crate::contracts::Job;
use crate::entities::*;
use crate::game::*;
use crate::rival::Rival;
use crate::shop::{MAX_LEVEL, MenuItem, StationTab};

const PANEL: Color = Color::new(0.04, 0.06, 0.1, 0.85);
const PANEL_EDGE: Color = Color::new(0.3, 0.45, 0.55, 0.6);
const TEXT: Color = Color::new(0.85, 0.9, 0.95, 1.0);
const DIM: Color = Color::new(0.5, 0.55, 0.62, 1.0);
const ACCENT: Color = Color::new(0.4, 0.9, 0.5, 1.0);
const DANGER: Color = Color::new(1.0, 0.4, 0.35, 1.0);
const NEUTRAL_SHIP: Color = Color::new(0.95, 0.85, 0.4, 1.0);
const SCANNED: Color = Color::new(0.8, 0.5, 1.0, 1.0);
const WANTED: Color = Color::new(1.0, 0.45, 0.85, 1.0);
const SHIELD: Color = Color::new(0.4, 0.7, 1.0, 1.0);
const STATUS_RECT: Rect = Rect { x: 12.0, y: 12.0, w: 270.0, h: 212.0 };
/// The minimap shows this far around the player in each direction.
const MINIMAP_RANGE: f32 = 5000.0;

pub fn draw(game: &Game) {
    draw_status(game);
    draw_performance(game);
    draw_minimap(game);
    draw_pointers(game);
    draw_prompts(game);
    draw_contracts(game);
    if let Mode::Docked { station, tab, selected } = game.mode {
        draw_station_menu(game, station, tab, selected);
    }
    if game.show_map {
        draw_sector_map(game);
    }
    if let Some((overlay, selected)) = game.overlay {
        draw_overlay(game, overlay, selected);
    }
    draw_messages(game);
}

fn panel(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle_lines(x, y, w, h, 1.5, PANEL_EDGE);
}

fn centered_text(text: &str, y: f32, size: f32, color: Color) {
    let w = measure_text(text, None, size as u16, 1.0).width;
    draw_text(text, (screen_width() - w) / 2.0, y, size, color);
}

fn bar(x: f32, y: f32, w: f32, label: &str, value: f32, max: f32, color: Color) {
    draw_text(label, x, y + 10.0, 16.0, DIM);
    let bx = x + 52.0;
    let bw = w - 52.0;
    draw_rectangle(bx, y, bw, 12.0, Color::new(1.0, 1.0, 1.0, 0.08));
    draw_rectangle(bx, y, bw * (value / max).clamp(0.0, 1.0), 12.0, color);
    let amount = format!("{:.0}/{:.0}", value.max(0.0), max);
    let tw = measure_text(&amount, None, 14, 1.0).width;
    draw_text(&amount, bx + bw - tw - 3.0, y + 10.0, 14.0, TEXT);
}

fn draw_status(game: &Game) {
    let p = &game.player;
    let Rect { x, y, w, h } = STATUS_RECT;
    panel(x, y, w, h);
    draw_text(format!("${}", p.credits), x + 12.0, y + 30.0, 30.0, ACCENT);
    let parts = format!("{} parts", p.parts);
    let pw = measure_text(&parts, None, 16, 1.0).width;
    draw_text(&parts, x + w - pw - 12.0, y + 28.0, 16.0, Color::new(0.75, 0.8, 0.9, 1.0));

    let iw = w - 24.0;
    let hull_color = if p.hull < p.upgrades.max_hull() * 0.3 { DANGER } else { Color::new(0.85, 0.35, 0.3, 1.0) };
    let fuel_color = if p.fuel < p.upgrades.max_fuel() * 0.2 { DANGER } else { Color::new(0.95, 0.7, 0.2, 1.0) };
    let capacity = p.upgrades.cargo_capacity();
    bar(x + 12.0, y + 44.0, iw, "HULL", p.hull, p.upgrades.max_hull(), hull_color);
    let max_shield = p.upgrades.max_shield();
    if max_shield > 0.0 {
        // A thin strip along the bottom of the hull bar.
        draw_rectangle(x + 64.0, y + 54.0, (iw - 52.0) * (p.shield / max_shield).clamp(0.0, 1.0), 3.0, SHIELD);
    }
    bar(x + 12.0, y + 62.0, iw, "FUEL", p.fuel, p.upgrades.max_fuel(), fuel_color);
    bar(x + 12.0, y + 80.0, iw, "CARGO", cargo_total(&p.cargo) as f32, capacity as f32, Color::new(0.3, 0.6, 0.95, 1.0));

    // Two-column legend: icon, name, units held, and unit price, so the icons are easy to learn.
    let col_w = iw / 2.0;
    for (i, ore) in Ore::ALL.into_iter().enumerate() {
        let cx = x + 12.0 + (i % 2) as f32 * col_w;
        let cy = y + 110.0 + (i / 2) as f32 * 18.0;
        let n = p.cargo[ore as usize];
        ore.draw_icon(vec2(cx + 7.0, cy - 5.0), 5.5, -0.5);
        let color = if n > 0 { ore.color() } else { DIM };
        draw_text(format!("{} {n}", ore.name()), cx + 18.0, cy, 15.0, color);
        let price = format!("${}", ore.price());
        let pw = measure_text(&price, None, 13, 1.0).width;
        draw_text(&price, cx + col_w - pw - 8.0, cy, 13.0, DIM);
    }
    draw_text(format!("hold worth ${}", game.sale_value()), x + 12.0, y + h - 10.0, 14.0, DIM);
    let (zone_name, zone_color) = zone(game.danger());
    let zw = measure_text(zone_name, None, 14, 1.0).width;
    draw_text(zone_name, x + w - zw - 12.0, y + h - 10.0, 14.0, zone_color);
}

/// Active contracts, under the status panel.
fn draw_contracts(game: &Game) {
    let p = &game.player;
    if p.contracts.is_empty() {
        return;
    }
    let Rect { x, y, w, h } = STATUS_RECT;
    let top = y + h + 8.0;
    let lines: Vec<String> = p
        .contracts
        .iter()
        .map(|c| {
            let progress = match c.job {
                Job::Deliver { ore, amount, .. } => format!(" ({}/{amount})", p.cargo[ore as usize].min(amount)),
                Job::Bounty { .. } => String::new(),
            };
            format!("{}{progress}", c.describe(game.station_names()))
        })
        .collect();
    let widest = lines.iter().map(|l| measure_text(l, None, 14, 1.0).width).fold(w - 24.0, f32::max);
    panel(x, top, widest + 24.0, 24.0 + 18.0 * lines.len() as f32);
    draw_text("CONTRACTS", x + 12.0, top + 17.0, 14.0, Color::new(0.45, 0.75, 0.9, 1.0));
    for (i, line) in lines.iter().enumerate() {
        draw_text(line, x + 12.0, top + 36.0 + i as f32 * 18.0, 14.0, TEXT);
    }
}

/// Map color for a rival, from what the player knows about it.
fn ship_color(game: &Game, r: &Rival, targets: &[u32]) -> Color {
    if targets.contains(&r.id) {
        WANTED
    } else if r.shows_hostile() {
        DANGER
    } else if r.pirate && game.scanned(r) {
        SCANNED
    } else {
        NEUTRAL_SHIP
    }
}

fn bounty_targets(game: &Game) -> Vec<u32> {
    game.player
        .contracts
        .iter()
        .filter_map(|c| match c.job {
            Job::Bounty { target, .. } => Some(target),
            _ => None,
        })
        .collect()
}

/// FPS plus a graph of recent frame times, so hitches are visible when they happen.
fn draw_performance(game: &Game) {
    let times = &game.frame_times;
    if times.is_empty() {
        return;
    }
    let (w, h) = (230.0, 66.0);
    let (x, y) = (screen_width() - w - 12.0, 12.0);
    panel(x, y, w, h);

    let recent: Vec<f32> = times.iter().rev().take(60).copied().collect();
    let fps = recent.len() as f32 / recent.iter().sum::<f32>().max(1e-6);
    let worst = recent.iter().fold(0.0f32, |m, &t| m.max(t)) * 1000.0;
    draw_text(format!("FPS {fps:.0}"), x + 10.0, y + 20.0, 20.0, TEXT);
    // Game work per frame next to the worst frame: if frames are slow while the
    // game's own work stays small, the hold-up is outside the game.
    let worst_text = format!("game {:.1} ms  worst {worst:.0} ms", game.cpu_ms);
    let ww = measure_text(&worst_text, None, 14, 1.0).width;
    draw_text(&worst_text, x + w - ww - 10.0, y + 19.0, 14.0, DIM);

    // Bars over the last FRAME_HISTORY frames, 0..50 ms tall; red when far slower than usual.
    let (gx, gy, gw, gh) = (x + 10.0, y + 28.0, w - 20.0, h - 34.0);
    let mut sorted: Vec<f32> = times.iter().copied().collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let typical = sorted[sorted.len() / 2];
    let to_y = |ms: f32| gy + gh - (ms / 50.0).min(1.0) * gh;
    for ms in [16.7, 33.3] {
        draw_line(gx, to_y(ms), gx + gw, to_y(ms), 1.0, Color::new(1.0, 1.0, 1.0, 0.15));
    }
    let bar = gw / times.len().max(1) as f32;
    for (i, &t) in times.iter().enumerate() {
        let color = if t > typical * 1.5 { DANGER } else { ACCENT };
        let top = to_y(t * 1000.0);
        draw_rectangle(gx + i as f32 * bar, top, bar.max(1.0), gy + gh - top, Color { a: 0.8, ..color });
    }
}

/// Local radar centered on the player.
fn draw_minimap(game: &Game) {
    let size = 180.0;
    let (x, y) = (screen_width() - size - 12.0, screen_height() - size - 12.0);
    panel(x, y, size, size);
    let center = vec2(x, y) + Vec2::splat(size / 2.0);
    let scale = size / (MINIMAP_RANGE * 2.0);
    let map = |p: Vec2| -> Option<Vec2> {
        let off = (p - game.player.pos) * scale;
        (off.x.abs() < size / 2.0 - 2.0 && off.y.abs() < size / 2.0 - 2.0).then_some(center + off)
    };

    let rock = Color::new(0.6, 0.58, 0.55, 0.6);
    for m in game.asteroids.iter().filter_map(|a| map(a.pos)) {
        draw_rectangle(m.x - 0.75, m.y - 0.75, 1.5, 1.5, rock);
    }
    for m in game.stations.iter().filter_map(|s| map(s.pos)) {
        draw_rectangle(m.x - 3.0, m.y - 3.0, 6.0, 6.0, WHITE);
    }
    let targets = bounty_targets(game);
    for r in &game.rivals {
        if let Some(m) = map(r.pos) {
            draw_circle(m.x, m.y, if r.boss { 4.5 } else { 2.5 }, ship_color(game, r, &targets));
        }
    }
    draw_circle(center.x, center.y, 3.0, Player::COLOR);
    let view = vec2(screen_width(), screen_height()) * scale;
    draw_rectangle_lines(center.x - view.x / 2.0, center.y - view.y / 2.0, view.x, view.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.25));
    draw_text("TAB: map", x + 6.0, y + size - 6.0, 13.0, DIM);
}

/// Whole-world map with every station labeled.
fn draw_sector_map(game: &Game) {
    let size = (screen_width().min(screen_height()) - 80.0).max(200.0);
    let (x, y) = ((screen_width() - size) / 2.0, (screen_height() - size) / 2.0);
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5));
    panel(x, y, size, size);
    let scale = size / (WORLD_HALF * 2.0);
    let map = |p: Vec2| vec2(x, y) + (p + Vec2::splat(WORLD_HALF)) * scale;

    let rock = Color::new(0.6, 0.58, 0.55, 0.35);
    for a in &game.asteroids {
        let m = map(a.pos);
        draw_rectangle(m.x, m.y, 1.0, 1.0, rock);
    }
    let destinations: Vec<usize> = game
        .player
        .contracts
        .iter()
        .filter_map(|c| match c.job {
            Job::Deliver { to, .. } => Some(to),
            _ => None,
        })
        .collect();
    for (i, s) in game.stations.iter().enumerate() {
        let m = map(s.pos);
        draw_rectangle(m.x - 4.0, m.y - 4.0, 8.0, 8.0, WHITE);
        if destinations.contains(&i) {
            draw_rectangle_lines(m.x - 8.0, m.y - 8.0, 16.0, 16.0, 2.0, ACCENT);
        }
        let label = if i == game.home { format!("{} (home)", s.name) } else { s.name.clone() };
        let w = measure_text(&label, None, 16, 1.0).width;
        draw_text(&label, m.x - w / 2.0, m.y + 20.0, 16.0, Color::new(0.6, 0.9, 0.7, 1.0));
    }
    let targets = bounty_targets(game);
    for r in &game.rivals {
        let m = map(r.pos);
        draw_circle(m.x, m.y, if r.boss || targets.contains(&r.id) { 4.0 } else { 2.0 }, ship_color(game, r, &targets));
    }
    let m = map(game.player.pos);
    let heading = m + dir(game.player.angle) * 12.0;
    draw_line(m.x, m.y, heading.x, heading.y, 2.0, Player::COLOR);
    draw_circle(m.x, m.y, 4.5, Player::COLOR);

    draw_text("SECTOR MAP", x + 14.0, y + 28.0, 24.0, TEXT);
    let hint = "TAB to close";
    let hw = measure_text(hint, None, 16, 1.0).width;
    draw_text(hint, x + size - hw - 14.0, y + 26.0, 16.0, DIM);
}

/// Arrow at the screen edge pointing at something off-screen. The camera is 1:1
/// and centered on the player, so world offsets map straight to screen offsets.
fn edge_pointer(game: &Game, target: Vec2, color: Color, label: &str) {
    let center = vec2(screen_width(), screen_height()) / 2.0;
    let offset = target - game.player.pos;
    let margin = 36.0;
    let half = center - Vec2::splat(margin);
    if offset.x.abs() < half.x && offset.y.abs() < half.y {
        return;
    }
    let d = offset.normalize_or_zero();
    let t = (half.x / d.x.abs()).min(half.y / d.y.abs());
    let mut tip = center + d * t;
    // Slide out from under the status panel rather than hide behind it.
    let (panel_right, panel_bottom) = (STATUS_RECT.x + STATUS_RECT.w + 20.0, STATUS_RECT.y + STATUS_RECT.h + 30.0);
    if tip.x < panel_right && tip.y < panel_bottom {
        if offset.y.abs() * half.x > offset.x.abs() * half.y {
            tip.x = panel_right;
        } else {
            tip.y = panel_bottom;
        }
    }
    let side = vec2(-d.y, d.x);
    draw_triangle(tip, tip - d * 14.0 + side * 7.0, tip - d * 14.0 - side * 7.0, color);
    let text = format!("{label} {:.0}", offset.length());
    let tw = measure_text(&text, None, 14, 1.0).width;
    let at = tip - d * 26.0;
    draw_text(&text, at.x - tw / 2.0, at.y + 4.0, 14.0, color);
}

fn draw_pointers(game: &Game) {
    if matches!(game.mode, Mode::Dead { .. }) {
        return;
    }
    let station = nearest_station(&game.stations, game.player.pos);
    edge_pointer(game, station.pos, Color::new(0.5, 0.95, 0.6, 0.9), &station.name);
    let targets = bounty_targets(game);
    for r in game.rivals.iter().filter(|r| r.shows_hostile() || r.boss || targets.contains(&r.id)) {
        let (color, label) = if targets.contains(&r.id) {
            (WANTED, format!("WANTED {}", r.title()))
        } else {
            (DANGER, r.title())
        };
        edge_pointer(game, r.pos, color, &label);
    }
}

fn draw_prompts(game: &Game) {
    let p = &game.player;
    let bottom = screen_height() - 40.0;
    match game.mode {
        Mode::Flying => {
            let station = nearest_station(&game.stations, p.pos);
            if p.pos.distance(station.pos) < DOCK_RANGE {
                centered_text(&format!("Press E to dock at {}   (weapons offline)", station.name), bottom, 24.0, ACCENT);
            } else if p.fuel <= 0.0 {
                let text = format!("Out of fuel! Press T to call a tow (${})", game.tow_cost());
                centered_text(&text, bottom, 24.0, DANGER);
            }
        }
        Mode::Dead { .. } => {
            centered_text("SHIP DESTROYED", screen_height() / 2.0 - 20.0, 48.0, DANGER);
            let text = format!("Respawning at {}...", game.stations[game.home].name);
            centered_text(&text, screen_height() / 2.0 + 16.0, 20.0, DIM);
        }
        Mode::Docked { .. } => {}
    }
    let mute = if game.muted { "M unmute" } else { "M mute" };
    let mut extras = String::new();
    if p.upgrades.has(crate::shop::Gear::Afterburner) {
        extras.push_str("SHIFT boost   ");
    }
    if p.upgrades.has(crate::shop::Gear::Missiles) {
        extras.push_str("F missile   ");
    }
    draw_text(
        format!("W/S thrust   A/D turn   SPACE fire   {extras}E dock   TAB map   {mute}   ESC menu"),
        12.0,
        screen_height() - 14.0,
        16.0,
        Color::new(0.6, 0.65, 0.7, 0.6),
    );
}

fn draw_messages(game: &Game) {
    let mut y = 40.0;
    for m in game.messages.iter().rev().take(5) {
        let alpha = m.time.min(1.0);
        centered_text(&m.text, y, 20.0, Color { a: alpha, ..TEXT });
        y += 24.0;
    }
}

fn draw_overlay(game: &Game, overlay: Overlay, selected: usize) {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
    let items = game.overlay_items(overlay);
    let row_h = 34.0;
    let w = 420.0f32.min(screen_width() - 24.0);
    let h = 120.0 + row_h * items.len() as f32;
    let x = (screen_width() - w) / 2.0;
    let y = (screen_height() - h) / 2.0;
    panel(x, y, w, h);

    let title = match overlay {
        Overlay::Title => "XENITE RUSH",
        Overlay::Pause => "PAUSED",
    };
    let tw = measure_text(title, None, 40, 1.0).width;
    draw_text(title, x + (w - tw) / 2.0, y + 50.0, 40.0, ACCENT);

    for (i, (_, label)) in items.iter().enumerate() {
        let ry = y + 74.0 + i as f32 * row_h;
        if i == selected {
            draw_rectangle(x + 10.0, ry, w - 20.0, row_h - 4.0, Color::new(0.3, 0.6, 0.4, 0.3));
        }
        let lw = measure_text(label, None, 22, 1.0).width;
        draw_text(label, x + (w - lw) / 2.0, ry + 22.0, 22.0, TEXT);
    }
    let hint = "W/S select    ENTER choose";
    let hw = measure_text(hint, None, 16, 1.0).width;
    draw_text(hint, x + (w - hw) / 2.0, y + h - 16.0, 16.0, DIM);
}

fn draw_station_menu(game: &Game, station: usize, tab: usize, selected: usize) {
    let p = &game.player;
    let items = game.menu_items(station, StationTab::ALL[tab]);
    let row_h = 28.0;
    let header_h = 24.0;
    let headers = items.iter().filter_map(|i| i.section()).collect::<std::collections::BTreeSet<_>>().len();
    let w = 680.0f32.min(screen_width() - 24.0);
    let h = 150.0 + row_h * items.len() as f32 + header_h * headers as f32;
    let x = (screen_width() - w) / 2.0;
    let y = ((screen_height() - h) / 2.0).max(12.0);
    panel(x, y, w, h);

    draw_text(game.stations[station].name.to_uppercase(), x + 20.0, y + 34.0, 28.0, TEXT);
    let credits = format!("${}   {} parts", p.credits, p.parts);
    let cw = measure_text(&credits, None, 24, 1.0).width;
    draw_text(&credits, x + w - cw - 20.0, y + 32.0, 24.0, ACCENT);

    // Tab strip.
    let tab_w = (w - 40.0) / StationTab::ALL.len() as f32;
    for (i, t) in StationTab::ALL.iter().enumerate() {
        let tx = x + 20.0 + i as f32 * tab_w;
        let active = i == tab;
        if active {
            draw_rectangle(tx, y + 46.0, tab_w - 6.0, 26.0, Color::new(0.3, 0.6, 0.4, 0.35));
        }
        let name = t.name();
        let nw = measure_text(name, None, 16, 1.0).width;
        draw_text(name, tx + (tab_w - 6.0 - nw) / 2.0, y + 64.0, 16.0, if active { TEXT } else { DIM });
    }

    let mut ry = y + 80.0;
    let mut section = None;
    for (i, &item) in items.iter().enumerate() {
        if item.section() != section {
            section = item.section();
            if let Some(title) = section {
                draw_text(title, x + 20.0, ry + 18.0, 15.0, Color::new(0.45, 0.75, 0.9, 1.0));
                draw_line(x + 20.0, ry + 22.0, x + w - 20.0, ry + 22.0, 1.0, PANEL_EDGE);
                ry += header_h;
            } else {
                ry += 8.0;
            }
        }
        let row = ry;
        ry += row_h;
        if i == selected {
            draw_rectangle(x + 8.0, row, w - 16.0, row_h - 2.0, Color::new(0.3, 0.6, 0.4, 0.3));
        }
        let (label, detail, price, available) = describe(game, station, item);
        let color = if available { TEXT } else { DIM };
        draw_text(&label, x + 20.0, row + 19.0, 20.0, color);
        draw_text(&detail, x + 290.0, row + 19.0, 16.0, DIM);
        let pw = measure_text(&price, None, 20, 1.0).width;
        draw_text(&price, x + w - pw - 20.0, row + 19.0, 20.0, if available { ACCENT } else { DIM });
    }
    if StationTab::ALL[tab] == StationTab::Contracts && items.len() == 1 {
        draw_text("No jobs posted right now.", x + 20.0, ry - 6.0, 16.0, DIM);
    }
    let hint = "A/D tab    W/S select    ENTER choose    ESC undock";
    let hw = measure_text(hint, None, 16, 1.0).width;
    draw_text(hint, x + (w - hw) / 2.0, y + h - 18.0, 16.0, DIM);
}

/// (label, detail, price text, whether it can be done right now)
fn describe(game: &Game, station: usize, item: MenuItem) -> (String, String, String, bool) {
    let p = &game.player;
    let price_tag = |(credits, parts): (u32, u32)| {
        let text = if parts > 0 { format!("${credits} +{parts}p") } else { format!("${credits}") };
        (text, p.credits >= credits && p.parts >= parts)
    };
    match item {
        MenuItem::Sell => {
            let value = game.sale_value();
            (
                "Sell cargo".into(),
                format!("{} units", cargo_total(&p.cargo)),
                format!("+${value}"),
                value > 0,
            )
        }
        MenuItem::Refuel => {
            let cost = game.refuel_cost();
            let price = if cost == 0 { "full".into() } else { format!("${cost}") };
            let detail = format!("{:.0}/{:.0}", p.fuel, p.upgrades.max_fuel());
            ("Refuel".into(), detail, price, cost > 0 && p.credits > 0)
        }
        MenuItem::Repair => {
            let cost = game.repair_cost();
            let price = if cost == 0 { "ok".into() } else { format!("${cost}") };
            let detail = format!("{:.0}/{:.0}", p.hull, p.upgrades.max_hull());
            ("Repair hull".into(), detail, price, cost > 0 && p.credits > 0)
        }
        MenuItem::Buy(u) => {
            let level = p.upgrades.level(u);
            let label = format!("{} {level}/{}", u.name(), u.max_level().min(MAX_LEVEL));
            match p.upgrades.cost(u) {
                Some(cost) => (label, u.blurb().into(), format!("${cost}"), p.credits >= cost),
                None => (label, u.blurb().into(), "MAX".into(), false),
            }
        }
        MenuItem::BuyHull(hull) => {
            let owned = p.upgrades.hull == hull;
            let (price, affordable) = price_tag(hull.price());
            let price = if owned { "FLYING".into() } else { price };
            (hull.name().into(), hull.blurb().into(), price, !owned && affordable)
        }
        MenuItem::BuyGear(g) => {
            let owned = p.upgrades.has(g);
            let (price, affordable) = price_tag(g.price());
            let price = if owned { "FITTED".into() } else { price };
            (g.name().into(), g.blurb().into(), price, !owned && affordable)
        }
        MenuItem::TakeContract(i) => {
            let c = &game.stations[station].offers[i];
            let room = p.contracts.len() < crate::contracts::MAX_ACTIVE;
            (c.describe(game.station_names()), String::new(), c.pay(), room)
        }
        MenuItem::Abandon(i) => {
            let c = &p.contracts[i];
            (c.describe(game.station_names()), String::new(), c.pay(), true)
        }
        MenuItem::Undock => ("Undock".into(), String::new(), String::new(), true),
    }
}
