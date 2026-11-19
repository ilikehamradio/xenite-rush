use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};

/// Discriminants index the saved level list, so new upgrades go at the end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Upgrade {
    Engine,
    Laser,
    FireRate,
    CargoHold,
    FuelTank,
    Armor,
    Magnet,
    Barrels,
}

impl Upgrade {
    pub const ALL: [Upgrade; 8] = [
        Upgrade::Engine,
        Upgrade::Laser,
        Upgrade::FireRate,
        Upgrade::CargoHold,
        Upgrade::FuelTank,
        Upgrade::Armor,
        Upgrade::Magnet,
        Upgrade::Barrels,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Upgrade::Engine => "Engine",
            Upgrade::Laser => "Laser Damage",
            Upgrade::FireRate => "Fire Rate",
            Upgrade::Barrels => "Gun Barrels",
            Upgrade::CargoHold => "Cargo Hold",
            Upgrade::FuelTank => "Fuel Tank",
            Upgrade::Armor => "Hull Armor",
            Upgrade::Magnet => "Ore Magnet",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Upgrade::Engine => "thrust, top speed, turning",
            Upgrade::Laser => "damage per shot; recoil from lv 3",
            Upgrade::FireRate => "shots per second",
            Upgrade::Barrels => "twin shot, then nose + wing guns",
            Upgrade::CargoHold => "more cargo units",
            Upgrade::FuelTank => "more fuel",
            Upgrade::Armor => "more hull",
            Upgrade::Magnet => "ore pull range",
        }
    }

    pub fn max_level(self) -> u8 {
        match self {
            Upgrade::Barrels => 2,
            _ => MAX_LEVEL,
        }
    }

    fn base_cost(self) -> u32 {
        match self {
            Upgrade::Engine => 120,
            Upgrade::Laser => 150,
            Upgrade::FireRate => 140,
            Upgrade::Barrels => 400,
            Upgrade::CargoHold => 100,
            Upgrade::FuelTank => 80,
            Upgrade::Armor => 130,
            Upgrade::Magnet => 70,
        }
    }
}

pub const MAX_LEVEL: u8 = 10;
/// Levels 6-10 cost far more than 1-5 and give half as much each (see `Upgrades::lv`).
const COST_MULTIPLIER: [u32; MAX_LEVEL as usize] = [1, 3, 6, 11, 18, 30, 48, 75, 115, 170];

/// Ship frames. Each scales the upgraded stats, so a hull is a trade-off rather
/// than a straight improvement, except for the expensive Corsair.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum HullClass {
    #[default]
    Prospector,
    Scout,
    Hauler,
    Gunship,
    Corsair,
}

/// Multipliers a hull applies to the upgraded stats; `fire` scales the time between shots.
pub struct HullStats {
    pub speed: f32,
    pub turn: f32,
    pub hull: f32,
    pub cargo: f32,
    pub fuel: f32,
    pub damage: f32,
    pub fire: f32,
}

impl HullClass {
    pub const ALL: [HullClass; 5] =
        [HullClass::Prospector, HullClass::Scout, HullClass::Hauler, HullClass::Gunship, HullClass::Corsair];

    pub fn name(self) -> &'static str {
        match self {
            HullClass::Prospector => "Prospector",
            HullClass::Scout => "Scout",
            HullClass::Hauler => "Hauler",
            HullClass::Gunship => "Gunship",
            HullClass::Corsair => "Corsair",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            HullClass::Prospector => "balanced starter frame",
            HullClass::Scout => "fast and nimble, thin hull",
            HullClass::Hauler => "double cargo, slow",
            HullClass::Gunship => "heavy guns and armor, small hold",
            HullClass::Corsair => "better at everything",
        }
    }

    pub fn stats(self) -> HullStats {
        let s = |speed, turn, hull, cargo, fuel, damage, fire| HullStats { speed, turn, hull, cargo, fuel, damage, fire };
        match self {
            HullClass::Prospector => s(1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0),
            HullClass::Scout => s(1.3, 1.25, 0.75, 0.8, 1.2, 1.0, 1.0),
            HullClass::Hauler => s(0.85, 0.85, 1.3, 2.0, 1.4, 0.9, 1.1),
            HullClass::Gunship => s(0.95, 1.0, 1.6, 0.7, 1.0, 1.35, 0.85),
            HullClass::Corsair => s(1.2, 1.15, 1.5, 1.3, 1.3, 1.25, 0.9),
        }
    }

    /// (credits, parts)
    pub fn price(self) -> (u32, u32) {
        match self {
            HullClass::Prospector => (2_000, 0),
            HullClass::Scout => (12_000, 0),
            HullClass::Hauler => (20_000, 5),
            HullClass::Gunship => (35_000, 15),
            HullClass::Corsair => (120_000, 50),
        }
    }
}

/// One-off special equipment, bought with credits and salvaged parts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Gear {
    Shield,
    Afterburner,
    Missiles,
    Refinery,
    Scanner,
}

impl Gear {
    pub const ALL: [Gear; 5] = [Gear::Shield, Gear::Afterburner, Gear::Missiles, Gear::Refinery, Gear::Scanner];

    pub fn name(self) -> &'static str {
        match self {
            Gear::Shield => "Shield Generator",
            Gear::Afterburner => "Afterburner",
            Gear::Missiles => "Homing Missiles",
            Gear::Refinery => "Ore Refinery",
            Gear::Scanner => "Pirate Scanner",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Gear::Shield => "soaks damage, recharges",
            Gear::Afterburner => "hold SHIFT: burst of speed",
            Gear::Missiles => "press F: seeks nearest ship",
            Gear::Refinery => "cargo sells for 25% more",
            Gear::Scanner => "unmasks nearby pirates",
        }
    }

    /// (credits, parts)
    pub fn price(self) -> (u32, u32) {
        match self {
            Gear::Shield => (15_000, 10),
            Gear::Afterburner => (8_000, 5),
            Gear::Missiles => (20_000, 15),
            Gear::Refinery => (25_000, 10),
            Gear::Scanner => (6_000, 4),
        }
    }
}

/// A ship's outfit: upgrade levels indexed by `Upgrade as usize`, hull and gear.
/// The level list is a Vec rather than an array so saves made before an upgrade
/// existed still load (missing entries read as level 0).
#[derive(Default, Serialize, Deserialize)]
pub struct Upgrades {
    levels: Vec<u8>,
    #[serde(default)]
    pub hull: HullClass,
    #[serde(default)]
    pub gear: Vec<Gear>,
}

impl Upgrades {
    /// A rival's outfit: each upgrade within a level of `tier` (0 to MAX_LEVEL),
    /// so ships of a tier are similar but not identical.
    pub fn rolled(tier: u8) -> Self {
        let levels = Upgrade::ALL
            .iter()
            .map(|&u| {
                let target = tier as i32 * u.max_level() as i32 / MAX_LEVEL as i32;
                (target + gen_range(-1, 2)).clamp(0, u.max_level() as i32) as u8
            })
            .collect();
        Self { levels, ..Default::default() }
    }

    pub fn random() -> Self {
        Self::rolled(gen_range(0, MAX_LEVEL as i32 + 1) as u8)
    }

    /// Overall level, 0 to MAX_LEVEL: the average of every upgrade's progress.
    pub fn rating(&self) -> u8 {
        let progress: f32 = Upgrade::ALL.iter().map(|&u| self.level(u) as f32 / u.max_level() as f32).sum();
        (progress / Upgrade::ALL.len() as f32 * MAX_LEVEL as f32).round() as u8
    }

    pub fn level(&self, u: Upgrade) -> u8 {
        self.levels.get(u as usize).copied().unwrap_or(0)
    }

    /// Price of the next level, or `None` if already maxed.
    pub fn cost(&self, u: Upgrade) -> Option<u32> {
        let level = self.level(u);
        (level < u.max_level()).then(|| u.base_cost() * COST_MULTIPLIER[level as usize])
    }

    pub fn raise(&mut self, u: Upgrade) {
        let i = u as usize;
        if self.levels.len() <= i {
            self.levels.resize(i + 1, 0);
        }
        self.levels[i] = (self.levels[i] + 1).min(u.max_level());
    }

    pub fn has(&self, g: Gear) -> bool {
        self.gear.contains(&g)
    }

    /// Effective level for the stat formulas: full steps to 5, half steps after.
    fn lv(&self, u: Upgrade) -> f32 {
        let l = self.level(u) as f32;
        l.min(5.0) + (l - 5.0).max(0.0) * 0.5
    }

    fn frame(&self) -> HullStats {
        self.hull.stats()
    }

    pub fn thrust(&self) -> f32 {
        (190.0 + 45.0 * self.lv(Upgrade::Engine)) * self.frame().speed
    }

    pub fn max_speed(&self) -> f32 {
        (230.0 + 35.0 * self.lv(Upgrade::Engine)) * self.frame().speed
    }

    /// Backward push per shot (speed units) once the laser is strong enough to
    /// kick: none below level 3, growing with damage after that, up to a cap.
    pub fn recoil(&self) -> f32 {
        (self.laser_damage() - 22.0).clamp(0.0, 25.0) * 0.3
    }

    pub fn turn_rate(&self) -> f32 {
        (3.6 + 0.3 * self.lv(Upgrade::Engine)) * self.frame().turn
    }

    pub fn laser_damage(&self) -> f32 {
        (10.0 + 6.0 * self.lv(Upgrade::Laser)) * self.frame().damage
    }

    pub fn fire_interval(&self) -> f32 {
        0.3 * 0.82f32.powf(self.lv(Upgrade::FireRate)) * self.frame().fire
    }

    pub fn barrels(&self) -> u8 {
        1 + self.level(Upgrade::Barrels)
    }

    /// (sideways offset of the muzzle, angle off the nose) per barrel.
    pub fn barrel_layout(&self) -> &'static [(f32, f32)] {
        match self.barrels() {
            1 => &[(0.0, 0.0)],
            2 => &[(-5.0, 0.0), (5.0, 0.0)],
            _ => &[(0.0, 0.0), (-12.0, 0.0), (12.0, 0.0)],
        }
    }

    pub fn cargo_capacity(&self) -> u32 {
        ((20.0 + 15.0 * self.lv(Upgrade::CargoHold)) * self.frame().cargo).round() as u32
    }

    pub fn max_fuel(&self) -> f32 {
        (100.0 + 60.0 * self.lv(Upgrade::FuelTank)) * self.frame().fuel
    }

    pub fn max_hull(&self) -> f32 {
        (100.0 + 50.0 * self.lv(Upgrade::Armor)) * self.frame().hull
    }

    pub fn magnet_range(&self) -> f32 {
        70.0 + 45.0 * self.lv(Upgrade::Magnet)
    }

    /// Shield capacity, if a generator is fitted.
    pub fn max_shield(&self) -> f32 {
        if self.has(Gear::Shield) { 40.0 + self.max_hull() * 0.3 } else { 0.0 }
    }
}

/// Station menu pages, switched with A/D or the arrow keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StationTab {
    Services,
    Upgrades,
    Shipyard,
    Contracts,
}

impl StationTab {
    pub const ALL: [StationTab; 4] = [StationTab::Services, StationTab::Upgrades, StationTab::Shipyard, StationTab::Contracts];

    pub fn name(self) -> &'static str {
        match self {
            StationTab::Services => "SERVICES",
            StationTab::Upgrades => "UPGRADES",
            StationTab::Shipyard => "SHIPYARD",
            StationTab::Contracts => "CONTRACTS",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Sell,
    Refuel,
    Repair,
    Buy(Upgrade),
    BuyHull(HullClass),
    BuyGear(Gear),
    /// Index into the station's contract offers.
    TakeContract(usize),
    /// Index into the player's active contracts.
    Abandon(usize),
    Undock,
}

impl MenuItem {
    /// Heading the item is listed under within its tab.
    pub fn section(self) -> Option<&'static str> {
        match self {
            MenuItem::Sell | MenuItem::Refuel | MenuItem::Repair => Some("SERVICES"),
            MenuItem::Buy(Upgrade::Laser | Upgrade::FireRate | Upgrade::Barrels) => Some("WEAPONS"),
            MenuItem::Buy(_) => Some("SHIP"),
            MenuItem::BuyHull(_) => Some("HULLS"),
            MenuItem::BuyGear(_) => Some("SPECIAL GEAR"),
            MenuItem::TakeContract(_) => Some("JOBS ON OFFER"),
            MenuItem::Abandon(_) => Some("YOUR CONTRACTS (ENTER to abandon)"),
            MenuItem::Undock => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolled_outfits_stay_near_their_tier() {
        for tier in 0..=MAX_LEVEL {
            for _ in 0..50 {
                let u = Upgrades::rolled(tier);
                for up in Upgrade::ALL {
                    assert!(u.level(up) <= up.max_level());
                }
                assert!(u.rating().abs_diff(tier) <= 1, "tier {tier} rated {}", u.rating());
            }
        }
    }

    #[test]
    fn maxed_outfit_rates_top_level() {
        let mut u = Upgrades::default();
        for up in Upgrade::ALL {
            for _ in 0..up.max_level() {
                u.raise(up);
            }
        }
        assert_eq!(u.rating(), MAX_LEVEL);
    }

    #[test]
    fn levels_past_five_still_help_but_less() {
        let mut u = Upgrades::default();
        let mut gains = Vec::new();
        for _ in 0..MAX_LEVEL {
            let before = u.max_hull();
            u.raise(Upgrade::Armor);
            gains.push(u.max_hull() - before);
        }
        assert!(gains[..5].iter().all(|&g| g == 50.0));
        assert!(gains[5..].iter().all(|&g| g == 25.0));
    }

    #[test]
    fn maxing_out_costs_far_more_than_before() {
        let total: u32 = Upgrade::ALL
            .iter()
            .map(|&u| (0..u.max_level()).map(|l| u.base_cost() * COST_MULTIPLIER[l as usize]).sum::<u32>())
            .sum();
        assert!(total > 300_000, "maxing out costs only {total}");
    }
}
