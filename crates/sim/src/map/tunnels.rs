use super::Map;
use crate::math::{Rect, Vec2, direction, right_of};
use crate::random::SeededRandom;
use crate::tracks::TrackCurve;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, PI};

/// A tunnel at the map's edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Tunnel {
    pub portal: Vec2,
    /// Points out of it, into the map.
    pub heading: f32,
    /// From its middle to its walls.
    pub half_width: f32,
    /// From the portal back to the map's edge, in its middle.
    pub length: f32,
    /// How much further that is for every metre to the right, as the edge may run aslant.
    pub slant: f32,
}

impl Tunnel {
    pub const TRACK_SPACING: f32 = 5.0;
    /// From the map's edge to the portal, at the least.
    pub const HILL_LENGTH: f32 = 40.0;
    /// Of one with two tracks.
    pub const HALF_WIDTH: f32 = 5.8;
    /// From its walls to the foot of the hill.
    pub const HILL_BESIDE: f32 = 14.2;
    /// From the middle of a track to the wall.
    pub const TRACK_TO_WALL: f32 = Self::HALF_WIDTH - Self::TRACK_SPACING / 2.0;
    const TRACK_INSIDE: f32 = 15.0;
    pub(super) const TRACK_OUTSIDE: f32 = 30.0;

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
        let beside = self.half_width + Self::HILL_BESIDE;
        let side = right_of(self.heading) * beside;
        let back = |right: f32| self.portal - direction(self.heading) * (self.length + self.slant * right);
        Rect { position: back(-beside) - side, size: Vec2::ZERO }
            .expand(back(beside) + side)
            .expand(self.portal - side)
            .expand(self.portal + side)
    }
}

/// From the middle of the edge, as a share of half its length.
const MAX_SIDEWAYS: f32 = 1200.0 / 2048.0;

/// Two tunnels on opposite edges, always the same ones for a map.
pub(super) fn generate_tunnels(map: &Map) -> [Tunnel; 2] {
    let mut random = SeededRandom::new(map.seed);
    let is_north_south = random.sample() * 2.0 >= 1.0;
    let distance = map.half_size() - Tunnel::HILL_LENGTH;

    let first = if is_north_south { FRAC_PI_2 } else { 0.0 };
    [first, first + PI].map(|heading| {
        let sideways = ((random.sample() as f32 * 2.0 - 1.0) * MAX_SIDEWAYS * map.half_size()).round_ties_even();
        Tunnel {
            portal: direction(heading) * -distance + right_of(heading) * sideways,
            heading,
            half_width: Tunnel::HALF_WIDTH,
            length: Tunnel::HILL_LENGTH,
            slant: 0.0,
        }
    })
}
