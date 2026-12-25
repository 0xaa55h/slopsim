//! Panels between the rails, after photographs: concrete slabs at an old station, rubber at a modern one.

use crate::model::Model;
use crate::model_builder::ModelBuilder;
use crate::tones::Tones;
use crate::tracks::to_world;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Vec2, Vec3, vec3};
use sim::math::{ceil_to_int, least};
use sim::stations::{Crosswalk, StationStyle};
use sim::tracks::TrackNetwork;

const RUBBER: Color = Color::srgb(0.17, 0.17, 0.18);
const PAVING: Color = Color::srgb(0.64, 0.63, 0.60);
const LINE: Color = Color::srgb(0.90, 0.90, 0.88);
const WARNING: Color = Color::srgb(0.95, 0.80, 0.10);
const OLD_SLAB: Color = Color::srgb(0.50, 0.45, 0.37);
const OLD_PAVING: Color = Color::srgb(0.60, 0.53, 0.42);

const RAIL_CENTRE: f32 = 0.75;
/// Half a rail and the groove for the wheels.
const RAIL_GAP: f32 = 0.115;
const RUBBER_REACH: f32 = 1.35;
const WARNING_FROM: f32 = 2.0;
const WARNING_TO: f32 = 2.4;
const LONGEST_RAMP: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrosswalkPart {
    Paving,
    Rubber,
    Warning,
}

/// What there is to see of a crosswalk with the tracks and platforms as they are now: pieces
/// between the rails and beside them, and how far a ramp at each end reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct CrosswalkLayout {
    pub pieces: Vec<(f32, f32, CrosswalkPart)>,
    pub ramp_before: f32,
    pub ramp_after: f32,
}

impl CrosswalkLayout {
    pub fn of(network: &TrackNetwork, crosswalk: &Crosswalk) -> Self {
        let meetings = crosswalk.meetings(network);
        let length = crosswalk.length();
        let is_on_platform = |along: f32| network.platforms().values().any(|p| p.has(crosswalk.point_at(along)));

        // Everything changes only at these places.
        let mut cuts = vec![0.0, length];
        for meeting in &meetings {
            for away in [RAIL_CENTRE - RAIL_GAP, RAIL_CENTRE + RAIL_GAP, RUBBER_REACH, WARNING_FROM, WARNING_TO] {
                cuts.extend([-1.0, 1.0].map(|side| meeting.along + side * away / meeting.squareness));
            }
        }
        const STEP: f32 = 0.25;
        let steps = ceil_to_int(length / STEP);
        for i in 0..steps {
            let mut low = length * i as f32 / steps as f32;
            let mut high = length * (i + 1) as f32 / steps as f32;
            let before = is_on_platform(low);
            if before == is_on_platform(high) {
                continue;
            }
            for _ in 0..10 {
                let half = (low + high) / 2.0;
                if is_on_platform(half) == before {
                    low = half;
                } else {
                    high = half;
                }
            }
            cuts.push((low + high) / 2.0);
        }
        cuts.retain(|cut| (0.0..=length).contains(cut));
        cuts.sort_by(f32::total_cmp);

        let mut pieces = Vec::new();
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let middle = (from + to) / 2.0;
            let away = least(meetings.iter().map(|m| (middle - m.along).abs() * m.squareness).chain([f32::INFINITY]));
            if to - from < 0.01 || (away - RAIL_CENTRE).abs() < RAIL_GAP || is_on_platform(middle) {
                continue;
            }
            let is_outside =
                meetings.first().is_some_and(|m| middle < m.along) || meetings.last().is_some_and(|m| middle > m.along);
            let part = if away < RUBBER_REACH {
                CrosswalkPart::Rubber
            } else if is_outside && away > WARNING_FROM && away < WARNING_TO {
                CrosswalkPart::Warning
            } else {
                CrosswalkPart::Paving
            };
            pieces.push((from, to, part));
        }
        Self {
            pieces,
            ramp_before: ramp(network, crosswalk.from, -crosswalk.direction()),
            ramp_after: ramp(network, crosswalk.to, crosswalk.direction()),
        }
    }
}

/// As far as there is room for it.
fn ramp(network: &TrackNetwork, end: Vec2, outward: Vec2) -> f32 {
    const STEP: f32 = 0.25;
    let platforms = || network.platforms().values();
    if platforms().any(|p| p.locate(end, 0.1).is_some()) {
        return 0.0;
    }
    let mut reach = STEP;
    while reach < LONGEST_RAMP {
        let next = end + outward * (reach + STEP);
        if network.find(next, 1.5).is_some() || platforms().any(|p| p.has(next)) {
            break;
        }
        reach += STEP;
    }
    reach
}

pub fn build(crosswalk: &Crosswalk, layout: &CrosswalkLayout) -> Model {
    const HALF: f32 = Crosswalk::HALF_WIDTH;
    const TOP: f32 = Crosswalk::TOP;
    let mut b = ModelBuilder::new();
    let is_old = crosswalk.style == StationStyle::Old;
    let ahead = to_world(crosswalk.direction(), 0.0);
    // X runs along the crosswalk, Z across it.
    let basis = Mat3::from_cols(ahead, Vec3::Y, ahead.cross(Vec3::Y));
    let place = Affine3A::from_mat3_translation(basis, to_world(crosswalk.from, 0.0));
    let mut block = |from: f32, to: f32, left: f32, right: f32, height: f32, color: Color| {
        let middle = vec3((from + to) / 2.0, height / 2.0, (left + right) / 2.0);
        b.block_at(place * Affine3A::from_translation(middle), vec3(to - from, height, right - left), color);
    };
    for &(from, to, part) in &layout.pieces {
        if is_old {
            // Two rows of slabs, no two quite level.
            let color = if part == CrosswalkPart::Rubber { OLD_SLAB } else { OLD_PAVING };
            block(from, to, -HALF, HALF, TOP - 0.03, color.darkened(0.35));
            block(from + 0.01, to - 0.01, -HALF, -0.02, TOP, color);
            block(from + 0.01, to - 0.01, 0.02, HALF, TOP - 0.012, color.darkened(0.06));
            continue;
        }
        let color = match part {
            CrosswalkPart::Rubber => RUBBER,
            CrosswalkPart::Warning => WARNING,
            CrosswalkPart::Paving => PAVING,
        };
        block(from, to, -HALF, HALF, TOP, color);
        // White lines along both sides, over the tracks only.
        if part == CrosswalkPart::Rubber {
            for side in [-1.0, 1.0] {
                let line = side * (HALF - 0.09);
                block(from, to, line - 0.05, line + 0.05, TOP + 0.004, LINE);
            }
        }
    }

    for (end, way, reach) in [(0.0, -1.0, layout.ramp_before), (crosswalk.length(), 1.0, layout.ramp_after)] {
        if reach <= 0.0 {
            continue;
        }
        let color = if is_old { OLD_PAVING } else { PAVING };
        let on = |along: f32, up: f32, across: f32| place.transform_point3(vec3(end + way * along, up, across));
        let slope = [on(0.0, TOP, -HALF), on(0.0, TOP, HALF), on(reach, 0.02, HALF), on(reach, 0.02, -HALF)];
        b.face(slope, Vec3::Y, color);
        for side in [-1.0, 1.0] {
            let z = side * HALF;
            let wall = [on(0.0, TOP, z), on(reach, 0.02, z), on(reach, 0.0, z), on(0.0, 0.0, z)];
            b.face(wall, basis.z_axis * side, color.darkened(0.1));
        }
    }
    b.build()
}
