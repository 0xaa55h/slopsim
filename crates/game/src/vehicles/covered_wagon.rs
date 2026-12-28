//! Covered wagon Habbillns with two sliding walls on each side. Heights are above the rail top. 23.264 m over buffers, pivots
//! 17.724 m apart and 4.275 m high are from a dimensioned drawing; the rest is measured on that and on one of
//! the wagon of České dráhy, and coloured after a photograph of 31 54 2780 001-8.

use crate::lettering::{Picture, Style};
use crate::model_builder::{ModelBuilder, at, end_wall, moved, side_wall};
use crate::tones::Tones;
use crate::vehicles::{LoadModel, VehicleModel, steps};
use bevy::color::Color;
use glam::{Affine3A, Vec2, vec2, vec3};

use super::freight_parts::{BOGIE, add_brake_gear, add_end_gear, add_hand_wheel, add_hook};

const LENGTH: f32 = 23.264;
const HALF_FRAME: f32 = 11.012;
const HALF_WIDTH: f32 = 1.46;
/// The sliding walls reach from the post in the middle to the end walls.
const WALL_FROM: f32 = 0.16;
const WALL_TO: f32 = 10.74;
const FLOOR: f32 = 1.22;
/// Half of the outline seen from the end, from the floor to the beam along the roof.
const OUTLINE: [Vec2; 6] = [
    vec2(HALF_WIDTH, FLOOR),
    vec2(HALF_WIDTH, 3.29),
    vec2(1.37, 3.60),
    vec2(1.13, 3.90),
    vec2(0.80, 4.10),
    vec2(0.40, 4.21),
];
const RUST_RED: Color = Color::srgb_u8(0x9a, 0x42, 0x36);
const ALUMINIUM: Color = Color::srgb_u8(0xc4, 0xc8, 0xcc);
const RIB: Color = Color::srgb_u8(0xdc, 0xdf, 0xe2);
const BLACK: Color = Color::srgb(0.10, 0.10, 0.11);
const LOGO: Color = Color::srgb_u8(0x1c, 0x5c, 0xa8);
const WHITE: Color = Color::srgb(0.90, 0.91, 0.92);

pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    // Its walls hide whatever is inside.
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: None,
        load: Some(LoadModel { empty: Vec::new(), full: Vec::new() }),
    }
}

/// A strip across the side and half of the roof, so far out from the walls.
fn add_strip(b: &mut ModelBuilder, side: f32, (from, to): (f32, f32), out: f32, color: Color) {
    let normal = |i: usize| -(OUTLINE[i + 1] - OUTLINE[i]).perp().normalize();
    let last = OUTLINE.len() - 1;
    // Corners move between the two faces that meet there, so that no gap opens.
    let corner = |i: usize| {
        let lift = (normal(i.saturating_sub(1)) + normal(i.min(last - 1))).normalize();
        OUTLINE[i] + lift * out
    };
    for i in 0..last {
        let point = |corner: Vec2, along: f32| at(side * corner.x, corner.y, along);
        let (low, high) = (corner(i), corner(i + 1));
        let outward = at(side * normal(i).x, normal(i).y, 0.0);
        b.face([point(low, from), point(low, to), point(high, to), point(high, from)], outward, color);
    }
}

fn build_body(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        add_side(b, side);
        add_frame(b, side);
    }
    b.block(at(0.0, 4.235, 0.0), vec3(0.86, 0.08, 2.0 * HALF_FRAME - 0.1), RUST_RED);
    b.block(at(0.0, FLOOR - 0.06, 0.0), vec3(2.0 * HALF_WIDTH - 0.06, 0.12, 2.0 * HALF_FRAME - 0.3), RUST_RED);
    b.block(at(0.0, 0.98, 0.0), vec3(0.7, 0.30, 2.0 * HALF_FRAME - 0.3), RUST_RED.darkened(0.3));
    for end in [-1.0, 1.0] {
        add_end(b, end);
    }
    add_brake_gear(b);
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    let beam = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, x, y, proud / 2.0), vec3(width, height, proud), color)
    };
    // The post between the walls, a little deeper than they are.
    add_strip(b, side, (-WALL_FROM, WALL_FROM), 0.001, RUST_RED.darkened(0.35));
    beam(b, 0.0, (FLOOR + 3.29) / 2.0, 0.10, 3.29 - FLOOR, 0.05, RIB);
    for end in [-1.0, 1.0] {
        let (from, to) = (end * WALL_FROM, end * WALL_TO);
        add_strip(b, side, (from.min(to), from.max(to)), 0.012, ALUMINIUM);
        let middle = end * (WALL_FROM + WALL_TO) / 2.0;
        // Rails along the wall: under it, where it bends, and under the roof.
        beam(b, middle, FLOOR + 0.07, WALL_TO - WALL_FROM, 0.14, 0.055, RIB);
        beam(b, middle, 3.27, WALL_TO - WALL_FROM, 0.13, 0.065, RIB);
        let ribs = (0..8).map(|i| 1.43 + i as f32 * 1.115);
        for along in ribs.chain([WALL_FROM + 0.06, WALL_TO - 0.06]) {
            beam(b, end * along, (FLOOR + 3.29) / 2.0, 0.085, 3.29 - FLOOR - 0.01, 0.045, RIB);
            add_strip(b, side, (end * along - 0.035, end * along + 0.035), 0.022, RIB);
        }
    }
    // The two panels with the lettering are painted.
    for (from, to) in [(-10.60, -9.29), (-9.18, -8.18)] {
        beam(b, (from + to) / 2.0, 2.28, to - from, 1.80, 0.020, RUST_RED);
    }
    beam(b, -8.68, 1.60, 0.86, 0.40, 0.024, BLACK);
    // Not to be pushed over a hump.
    for along in [-10.15, 10.35] {
        let place = |out: f32| wall.transform_point3(vec3(along, 1.66, out));
        b.tipped_cylinder(place(0.0), place(0.028), 0.20, 20, BLACK, BLACK, false);
        b.tipped_cylinder(place(0.0), place(0.034), 0.17, 20, WHITE, WHITE, false);
        let slash = [-0.12, 0.12].map(|by| wall.transform_point3(vec3(along + by, 1.66 - by, 0.036)));
        b.bar(slash[0], slash[1], 0.03, BLACK);
    }
}

/// The frame gets deeper between the bogies, and tubes run along it that move the walls.
fn add_frame(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, 1.36);
    b.block_at(moved(wall, 0.0, 1.03, -0.05), vec3(2.0 * HALF_FRAME - 0.12, 0.24, 0.10), RUST_RED);
    let belly = [vec2(-6.75, 0.915), vec2(6.75, 0.915), vec2(4.85, 0.42), vec2(-4.85, 0.42)];
    b.slab_at(wall, &belly, -0.09, -0.012, RUST_RED, true);
    b.block_at(moved(wall, 0.0, 0.43, -0.05), vec3(9.72, 0.03, 0.20), RUST_RED.darkened(0.15));
    let place = |along: f32, height: f32, out: f32| wall.transform_point3(vec3(along, height, out));
    b.bar(place(-10.6, 1.05, 0.08), place(10.6, 1.05, 0.08), 0.05, RUST_RED.lightened(0.08));
    for along in steps(-9.9, 1.8, 10.0) {
        b.block_at(moved(wall, along, 1.12, 0.05), vec3(0.12, 0.16, 0.12), RUST_RED.darkened(0.12));
    }
    for end in [-1.0, 1.0] {
        add_hook(b, wall, end * 7.25, 0.86);
    }
    add_hand_wheel(b, wall, -2.94, 0.68, 0.06);
}

fn add_end(b: &mut ModelBuilder, end: f32) {
    let wall = end_wall(end, 0.0);
    let right = OUTLINE.iter().copied();
    let left = OUTLINE.iter().rev().map(|corner| corner * vec2(-1.0, 1.0));
    let outline: Vec<_> = right.chain(left).map(|c| (c - vec2(0.0, 2.6)) * 1.012 + vec2(0.0, 2.6)).collect();
    b.slab_at(wall, &outline, WALL_TO - 0.02, 10.90, RUST_RED, true);
    let front = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, proud: f32| {
        let place = moved(wall, x, y, 10.90 + proud / 2.0);
        b.block_at(place, vec3(width, height, proud), RUST_RED.darkened(0.12));
    };
    for height in [1.72, 2.42, 3.12] {
        front(b, 0.0, height, 2.0 * HALF_WIDTH - 0.06, 0.07, 0.07);
    }
    for across in [-0.55, 0.55] {
        front(b, across, 2.68, 0.13, 2.86, 0.10);
    }
    for across in [-1.18, 1.18] {
        let place = |height: f32, out: f32| wall.transform_point3(vec3(across, height, 10.90 + out));
        b.bar(place(1.45, 0.10), place(2.10, 0.10), 0.03, BLACK);
        for height in [1.45, 2.10] {
            b.bar(place(height, 0.0), place(height, 0.11), 0.03, BLACK);
        }
    }
    add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, RUST_RED);
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.88);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        let write = |b: &mut ModelBuilder, wall: Affine3A, text: &str, x: f32, y: f32, height: f32| {
            b.write(moved(wall, x, y, 0.028), text, height, WHITE, NARROW.left())
        };
        for (text, y) in [("31  RIV", 2.98), ("54  ČD", 2.75), ("2780 001-8", 2.52), ("Habbillns", 2.29)] {
            write(b, wall, text, -10.48, y, 0.19);
        }
        for (text, y, height) in [
            ("          A     B     C", 3.02, 0.08),
            ("S     36,5  44,5  52,5", 2.92, 0.08),
            ("120         0,0 t", 2.82, 0.08),
            ("|← 22,0 m →|", 2.56, 0.09),
            ("27 500 kg", 2.38, 0.09),
            ("167 m³", 2.20, 0.09),
        ] {
            write(b, wall, text, -9.08, y, height);
        }
        // Across the ribs, as it is painted on them too.
        b.painted_picture(moved(wall, 4.37, 2.26, 0.052), Picture::CeskeDrahy, 2.25, LOGO);
        let frame = side_wall(side, 1.335);
        for (text, x, y) in [("31 54 2780 001-8", -5.0, 0.76), ("UIC", -2.2, 0.76), ("|← 17,72 m →|", 1.6, 0.76)] {
            write(b, frame, text, x, y, 0.09);
        }
    }
}
