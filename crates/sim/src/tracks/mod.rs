//! Track, what it is fitted with, and everything that helps to lay it.

pub mod crossover;
mod curve;
pub mod electrification;
mod equipment;
pub mod guides;
mod nearby;
mod network;
pub mod overhead;
pub mod path_finder;
pub mod planner;

pub use curve::TrackCurve;
pub use equipment::{Catenary, Sleepers, TrackBed, TrackEquipment};
pub use guides::TrackGuide;
pub use network::*;
pub use path_finder::TrackPath;

/// Height of the top of the rails above the ground.
pub const RAIL_TOP: f32 = 0.52;
/// Height of the contact wire above the ground.
pub const WIRE_HEIGHT: f32 = 6.0;

/// Places spread evenly over a length, about this far apart, with half a gap at both ends.
pub fn spread(length: f32, spacing: f32) -> impl Iterator<Item = f32> {
    let count = crate::math::round_to_int(length / spacing).max(1);
    (0..count).map(move |i| length * (i as f32 + 0.5) / count as f32)
}
