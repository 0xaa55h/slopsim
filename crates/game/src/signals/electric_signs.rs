//! Signs for electric locomotives. Local -Z is the direction of trains, so they face +Z.

use crate::model::{Model, Part};
use crate::model_builder::{ModelBuilder, rounded};
use crate::tracks::{overhead_model::CARRIER_HEIGHT, place};
use bevy::color::Color;
use glam::{Affine3A, Vec2, Vec3};
use sim::signals::{ElectricSign, ElectricSignKind};
use sim::tracks::{TrackCurve, WIRE_HEIGHT};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::{LazyLock, Mutex};

/// Half of a diagonal. Two signs fit between the wires.
pub const HALF: f32 = 0.28;
const SPACING: f32 = 0.6;
const MIDDLE: f32 = (WIRE_HEIGHT + CARRIER_HEIGHT) / 2.0 + 0.03;

const WHITE: Color = Color::srgb(0.96, 0.96, 0.95);
const BLUE: Color = Color::srgb(0.10, 0.45, 0.82);
const GREY: Color = Color::srgb(0.52, 0.56, 0.59);

/// Everything needed to show these signs.
pub fn build(signs: &[ElectricSign]) -> Vec<Part> {
    static ROD: LazyLock<Model> =
        LazyLock::new(|| ModelBuilder::make(|b| b.block(Vec3::Y / 2.0, Vec3::new(0.025, 1.0, 0.025), GREY)));
    let mut boards: BTreeMap<ElectricSignKind, Vec<Affine3A>> = BTreeMap::new();
    let mut rods = Vec::new();
    for sign in signs {
        let at = place_of(sign);
        // From the upper wire.
        let rod = (CARRIER_HEIGHT - at.translation.y) / at.matrix3.y_axis.y;
        rods.push(
            at * Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.035))
                * Affine3A::from_scale(Vec3::new(1.0, rod, 1.0)),
        );
        boards.entry(sign.kind).or_default().push(at);
    }
    let mut parts: Vec<_> = boards.into_iter().map(|(kind, places)| Part::shared(board(kind), places)).collect();
    if !rods.is_empty() {
        parts.push(Part::shared(&ROD, rods));
    }
    parts
}

/// The middle of a sign's board, between the two wires. More than two are made smaller to fit.
pub fn place_of(sign: &ElectricSign) -> Affine3A {
    let size = (2.0 / sign.slots as f32).min(1.0);
    let height = MIDDLE + ((sign.slots - 1) as f32 / 2.0 - sign.slot as f32) * SPACING * size;
    place(&TrackCurve::new(sign.on_track, sign.heading, 0.0, 0.0), 0.0, 0.0, height)
        * Affine3A::from_scale(Vec3::splat(size))
}

fn board(kind: ElectricSignKind) -> &'static Model {
    static BOARDS: Mutex<BTreeMap<ElectricSignKind, &'static Model>> = Mutex::new(BTreeMap::new());
    BOARDS.lock().unwrap().entry(kind).or_insert_with(|| Box::leak(Box::new(build_board(kind))))
}

/// Shapes are given in halves of the diagonal, from the middle.
fn build_board(kind: ElectricSignKind) -> Model {
    let mut b = ModelBuilder::new();
    let corners = diamond(1.0);
    b.slab(&rounded(0.024, &corners), -0.02, 0.0, GREY);
    b.slab(&rounded(0.02, &corners), 0.0, 0.01, WHITE);
    b.slab(&rounded(0.012, &diamond(0.86)), 0.0, 0.02, BLUE);
    match kind {
        ElectricSignKind::PrepareToLower => {
            stroke(&mut b, &[(-0.5, -0.19), (-0.04, -0.19)]);
            stroke(&mut b, &[(0.04, 0.19), (0.5, 0.19)]);
        }
        ElectricSignKind::Lower => stroke(&mut b, &[(-0.62, 0.0), (0.62, 0.0)]),
        ElectricSignKind::Raise => stroke(&mut b, &[(0.0, -0.62), (0.0, 0.62)]),
        ElectricSignKind::StartOfDc => {
            stroke(&mut b, &[(-0.36, 0.16), (0.36, 0.16)]);
            stroke(&mut b, &[(-0.36, -0.16), (0.36, -0.16)]);
        }
        ElectricSignKind::StartOfAc => {
            let wave = |i: i32| (-0.48 + 0.06 * i as f32, 0.24 * (TAU * i as f32 / 16.0).sin());
            stroke(&mut b, &(0..17).map(wave).collect::<Vec<_>>());
        }
        ElectricSignKind::NoWire => {
            for (half, front, color) in [(0.62, 0.03, WHITE), (0.4, 0.04, BLUE), (0.13, 0.05, WHITE)] {
                b.slab(&diamond(half), 0.0, front, color);
            }
        }
        ElectricSignKind::NoWireStraight => angle(&mut b, Vec2::Y),
        ElectricSignKind::NoWireLeft => angle(&mut b, Vec2::NEG_X),
        ElectricSignKind::NoWireRight => angle(&mut b, Vec2::X),
    }
    b.build()
}

fn diamond(half: f32) -> [Vec2; 4] {
    let size = half * HALF;
    [Vec2::new(0.0, -size), Vec2::new(size, 0.0), Vec2::new(0.0, size), Vec2::new(-size, 0.0)]
}

fn stroke(b: &mut ModelBuilder, points: &[(f32, f32)]) {
    const WIDTH: f32 = 0.17;
    for pair in points.windows(2) {
        let (from, to) = (Vec2::from(pair[0]) * HALF, Vec2::from(pair[1]) * HALF);
        let side = (to - from).normalize().perp() * WIDTH * HALF / 2.0;
        b.slab(&[from - side, to - side, to + side, from + side], 0.0, 0.03, WHITE);
    }
}

/// Two sides of a square standing on its corner, that point this way.
fn angle(b: &mut ModelBuilder, way: Vec2) {
    let side = way.perp() * 0.5;
    stroke(b, &[way * 0.08 - side, way * 0.58, way * 0.08 + side].map(<(f32, f32)>::from));
    b.slab(&diamond(0.12), 0.0, 0.03, WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Look, check_faces};

    #[test]
    fn every_sign_hangs_from_the_upper_wire() {
        for slots in 1..=4 {
            let sign = |slot| ElectricSign {
                kind: ElectricSignKind::ALL[slot as usize],
                on_track: Vec2::ZERO,
                heading: 0.3,
                slot,
                slots,
            };
            let signs: Vec<_> = (0..slots).map(sign).collect();
            let parts = build(&signs);
            assert_eq!(parts.len(), slots as usize + 1);
            let Look::Shared(_, rods, _) = &parts[slots as usize].look else { panic!("rods are repeated") };
            for rod in rods {
                assert!((rod.at.transform_point3(Vec3::Y).y - CARRIER_HEIGHT).abs() < 1e-4);
                assert!(rod.at.translation.y > WIRE_HEIGHT);
            }
        }
    }

    #[test]
    fn every_board_can_be_built() {
        for kind in ElectricSignKind::ALL {
            check_faces(&format!("{kind:?}"), &board(kind)[0].1);
        }
    }
}
