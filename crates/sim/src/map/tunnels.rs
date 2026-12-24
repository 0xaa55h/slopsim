use crate::math::{Rect, Vec2, direction, right_of};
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

/// Knuth's subtractive generator, with the constants .NET uses. Maps made by older versions of the
/// game had their tunnels from it, so it must give the same numbers for ever.
struct SeededRandom {
    seeds: [i32; 56],
    next: usize,
    next_behind: usize,
}

impl SeededRandom {
    fn new(seed: i32) -> Self {
        let mut seeds = [0; 56];
        let mut last = 161_803_398 - seed.checked_abs().unwrap_or(i32::MAX);
        seeds[55] = last;
        let mut next = 1;
        let mut at = 0;
        for _ in 1..55 {
            at += 21;
            if at >= 55 {
                at -= 55;
            }
            seeds[at] = next;
            next = last - next;
            if next < 0 {
                next += i32::MAX;
            }
            last = seeds[at];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let mut other = i + 30;
                if other >= 55 {
                    other -= 55;
                }
                seeds[i] = seeds[i].wrapping_sub(seeds[1 + other]);
                if seeds[i] < 0 {
                    seeds[i] += i32::MAX;
                }
            }
        }
        Self { seeds, next: 0, next_behind: 21 }
    }

    /// From 0 to just below 1.
    fn sample(&mut self) -> f64 {
        let step = |at: usize| if at + 1 >= 56 { 1 } else { at + 1 };
        (self.next, self.next_behind) = (step(self.next), step(self.next_behind));
        let mut number = self.seeds[self.next].wrapping_sub(self.seeds[self.next_behind]);
        if number == i32::MAX {
            number -= 1;
        }
        if number < 0 {
            number += i32::MAX;
        }
        self.seeds[self.next] = number;
        f64::from(number) * (1.0 / f64::from(i32::MAX))
    }
}
