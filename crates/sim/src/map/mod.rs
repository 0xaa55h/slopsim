//! What the map has before the player comes: tunnels and plants.

mod plant_planner;
mod tunnels;
mod vegetation;

pub use plant_planner::{plan_many, plan_one};
pub use tunnels::{Tunnel, generate_tunnels};
pub use vegetation::*;
