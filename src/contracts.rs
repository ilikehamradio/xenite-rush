//! Jobs posted at stations: haul ore somewhere, or hunt down a wanted pirate.

use macroquad::prelude::*;
use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};

use crate::entities::Ore;
use crate::rival::Rival;

/// Jobs a station keeps on its board.
pub const OFFERS_PER_STATION: usize = 3;
/// Jobs the player can hold at once.
pub const MAX_ACTIVE: usize = 3;

#[derive(Clone, Serialize, Deserialize)]
pub enum Job {
    /// Bring `amount` of `ore` to station `to`; handed over automatically on docking.
    Deliver { ore: Ore, amount: u32, to: usize },
    /// Destroy the rival with this id; paid the moment it goes down.
    Bounty { target: u32, name: String },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Contract {
    pub job: Job,
    pub reward: u32,
    /// Salvaged parts paid on top, needed for hulls and special gear.
    pub parts: u32,
}

impl Contract {
    /// One line for menus and the HUD. `station_name` resolves station indices.
    pub fn describe(&self, station_name: impl Fn(usize) -> String) -> String {
        match &self.job {
            Job::Deliver { ore, amount, to } => format!("Deliver {amount} {} to {}", ore.name(), station_name(*to)),
            Job::Bounty { name, .. } => format!("Destroy {name}"),
        }
    }

    pub fn pay(&self) -> String {
        if self.parts > 0 { format!("${} +{} parts", self.reward, self.parts) } else { format!("${}", self.reward) }
    }
}

/// A delivery from station `from` to another station, sized so each job is a
/// decent haul of cheap ore or a handful of rich ore.
pub fn delivery(from: usize, stations: &[Vec2]) -> Contract {
    let to = loop {
        let i = gen_range(0, stations.len());
        if i != from || stations.len() == 1 {
            break i;
        }
    };
    let ore = Ore::ALL[gen_range(0, 8)];
    let amount = (240 / ore.price()).clamp(3, 25) + gen_range(0, 4);
    let distance = stations[from].distance(stations[to]);
    let reward = amount * ore.price() * 2 + (distance / 12.0) as u32;
    let parts = 1 + ore as u32 / 3 + (distance / 8000.0) as u32;
    Contract { job: Job::Deliver { ore, amount, to }, reward, parts }
}

/// A bounty on `target`, paying more for tougher ships.
pub fn bounty(target: &Rival) -> Contract {
    let rating = target.upgrades.rating() as u32;
    let (reward, parts) = if target.boss { (9000, 25) } else { (500 + rating * 350, 2 + rating) };
    Contract { job: Job::Bounty { target: target.id, name: target.title() }, reward, parts }
}
