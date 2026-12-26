//! What the map has before the player comes: tunnels and plants.

mod ground;
mod plant_planner;
mod tunnels;
mod vegetation;

pub use ground::Map;
pub use plant_planner::{plan_many, plan_one};
pub use tunnels::Tunnel;
pub use vegetation::*;
