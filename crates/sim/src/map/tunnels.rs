use crate::math::{Rect, Vec2, direction, right_of};
use crate::random::SeededRandom;
use crate::tile_grid::TileGrid;
use crate::tracks::TrackCurve;
use std::f32::consts::{FRAC_PI_2, PI};

/// A double-track tunnel at the map's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tunnel {
    pub portal: Vec2,
    /// Points out of it, into the map.
    pub heading: f32,
}

impl Tunnel {
    pub const TRACK_SPACING: f32 = 5.0;
    /// From the map's edge to the portal.
    pub const HILL_LENGTH: f32 = 40.0;
    pub const HILL_HALF_WIDTH: f32 = 20.0;
    const TRACK_INSIDE: f32 = 15.0;
    const TRACK_OUTSIDE: f32 = 30.0;

    /// The two tracks, from inside the hill to a little way out of it.
    pub fn tracks(&self) -> [TrackCurve; 2] {
        [-0.5, 0.5].map(|side| {
            let start = self.portal - direction(self.heading) * Self::TRACK_INSIDE
                + right_of(self.heading) * side * Self::TRACK_SPACING;
            TrackCurve::new(start, self.heading, Self::TRACK_INSIDE + Self::TRACK_OUTSIDE, 0.0)
        })
    }

    /// The ground the hill stands on.
    pub fn hill(&self) -> Rect {
        let back = self.portal - direction(self.heading) * Self::HILL_LENGTH;
        let side = right_of(self.heading) * Self::HILL_HALF_WIDTH;
        Rect { position: back - side, size: Vec2::ZERO }
            .expand(back + side)
            .expand(self.portal - side)
            .expand(self.portal + side)
    }
}

const MAX_SIDEWAYS: f32 = 1200.0;

/// Two tunnels on opposite edges, always the same ones for a seed.
pub fn generate_tunnels(seed: i32) -> [Tunnel; 2] {
    let mut random = SeededRandom::new(seed);
    let is_north_south = random.sample() * 2.0 >= 1.0;
    let distance = TileGrid::HALF_WORLD_SIZE - Tunnel::HILL_LENGTH;

    let first = if is_north_south { FRAC_PI_2 } else { 0.0 };
    [first, first + PI].map(|heading| {
        let sideways = ((random.sample() as f32 * 2.0 - 1.0) * MAX_SIDEWAYS).round_ties_even();
        Tunnel { portal: direction(heading) * -distance + right_of(heading) * sideways, heading }
    })
}
