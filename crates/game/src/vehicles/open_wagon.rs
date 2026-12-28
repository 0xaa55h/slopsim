//! Open wagon Eas-u of ČD Cargo with high walls and two doors on each side, empty or full of coal. Heights are above the rail
//! top. 14.04 m over buffers and pivots 9 m apart (lettering and data sheet); the rest is measured on a
//! photograph of 31 54 5958 691-5, with the four axles as the scale.

use crate::lettering::Style;
use crate::model_builder::{ModelBuilder, at, end_wall, facing, moved, side_wall};
use crate::tones::Tones;
use crate::vehicles::{LoadModel, VehicleModel, aside, between};
use bevy::color::Color;
use glam::{Affine3A, EulerRot, Quat, Vec2, Vec3, vec2, vec3};
use sim::random::SeededRandom;

use super::freight_parts::{BOGIE, add_brake_gear, add_end_gear, add_hand_wheel, add_hook};

const LENGTH: f32 = 14.04;
const HALF_LENGTH: f32 = 6.40;
const HALF_WIDTH: f32 = 1.42;
/// Ribs stand out from the wall, one after each twelfth of the length.
const RIB_DEPTH: f32 = 0.08;
const PITCH: f32 = HALF_LENGTH * 2.0 / 12.0;
const SILL_BOTTOM: f32 = 1.00;
const FLOOR: f32 = 1.26;
const TOP: f32 = 3.30;
const BROWN: Color = Color::srgb_u8(0x70, 0x44, 0x3f);
const RIB: Color = Color::srgb_u8(0x61, 0x3a, 0x36);
const GAP: Color = Color::srgb_u8(0x38, 0x21, 0x1f);
const INSIDE: Color = Color::srgb_u8(0x5b, 0x3d, 0x35);
const RUST: Color = Color::srgb_u8(0x6b, 0x4a, 0x38);
const METAL: Color = Color::srgb(0.30, 0.24, 0.23);
const UNDERFRAME: Color = Color::srgb(0.14, 0.13, 0.13);
const CREAM: Color = Color::srgb_u8(0xea, 0xdf, 0xb4);
const COAL: Color = Color::srgb(0.085, 0.085, 0.095);

pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: None,
        load: Some(LoadModel { empty: Vec::new(), full: ModelBuilder::make(build_coal) }),
    }
}

/// Two heaps under the chutes it is loaded from, that slope down to the walls.
fn build_coal(b: &mut ModelBuilder) {
    const ACROSS: usize = 8;
    const ALONG: usize = 36;
    const HALF: Vec2 = vec2(1.355, 6.335);
    let mut random = SeededRandom::new(58);
    let height = |x: f32, z: f32| {
        let to_side = 1.0 - (x / HALF.x).powi(2);
        let to_middle = ((z.abs() - 3.1) / 3.2).clamp(-1.0, 1.0);
        2.86 + 0.62 * to_side * (1.0 - 0.75 * to_middle * to_middle)
    };
    let place = |i: usize, count: usize, half: f32| (i as f32 / count as f32 * 2.0 - 1.0) * half;
    let points: Vec<Vec3> = (0..=ALONG)
        .flat_map(|j| (0..=ACROSS).map(move |i| (i, j)))
        .map(|(i, j)| {
            let (x, z) = (place(i, ACROSS, HALF.x), place(j, ALONG, HALF.y));
            // The edges stay where they are, so that there is no gap at the walls.
            let is_inside = (1..ACROSS).contains(&i) && (1..ALONG).contains(&j);
            let [dx, dz] = [0, 1].map(|_| if is_inside { between(&mut random, -0.05, 0.05) } else { 0.0 });
            at(x + dx, height(x, z) + between(&mut random, -0.05, 0.05), z + dz)
        })
        .collect();
    for j in 0..ALONG {
        for i in 0..ACROSS {
            let corner = |i: usize, j: usize| points[j * (ACROSS + 1) + i];
            let corners = [corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
            b.face(corners, Vec3::Y, COAL.lightened(between(&mut random, 0.0, 0.05)));
        }
    }
    // Large pieces on top.
    for _ in 0..70 {
        let (x, z) = (between(&mut random, -1.15, 1.15), between(&mut random, -6.0, 6.0));
        let size = between(&mut random, 0.10, 0.22);
        let turn = Quat::from_euler(EulerRot::XYZ, between(&mut random, 0.2, 1.3), between(&mut random, 0.0, 3.0), 0.4);
        let lump = Affine3A::from_rotation_translation(turn, at(x, height(x, z) + 0.01, z));
        b.block_at(lump, vec3(size, size * 0.7, size * 1.2), COAL.lightened(between(&mut random, 0.02, 0.08)));
    }
}

fn build_body(b: &mut ModelBuilder) {
    const WALL: f32 = 0.05;
    for side in [-1.0, 1.0] {
        b.block(
            at(side * (HALF_WIDTH - WALL / 2.0), (FLOOR + TOP) / 2.0, 0.0),
            vec3(WALL, TOP - FLOOR, 2.0 * HALF_LENGTH),
            BROWN,
        );
        // What is seen from above, darker than outside.
        let inner = HALF_WIDTH - WALL - 0.004;
        b.face(
            [
                at(side * inner, FLOOR, -HALF_LENGTH),
                at(side * inner, FLOOR, HALF_LENGTH),
                at(side * inner, TOP, HALF_LENGTH),
                at(side * inner, TOP, -HALF_LENGTH),
            ],
            at(-side, 0.0, 0.0),
            INSIDE,
        );
        add_side(b, side);
    }
    for end in [-1.0, 1.0] {
        b.block(
            at(0.0, (FLOOR + TOP) / 2.0, end * (HALF_LENGTH - WALL / 2.0)),
            vec3(2.0 * HALF_WIDTH, TOP - FLOOR, WALL),
            BROWN,
        );
        let inner = HALF_LENGTH - WALL - 0.004;
        b.face(
            [
                at(-HALF_WIDTH, FLOOR, end * inner),
                at(HALF_WIDTH, FLOOR, end * inner),
                at(HALF_WIDTH, TOP, end * inner),
                at(-HALF_WIDTH, TOP, end * inner),
            ],
            at(0.0, 0.0, -end),
            INSIDE,
        );
        add_end(b, end);
    }
    // Floor of steel plates.
    for i in 0..12 {
        b.block(
            at(0.0, FLOOR - 0.02, (i as f32 - 5.5) * (PITCH - 0.002)),
            vec3(2.0 * HALF_WIDTH, 0.06, PITCH - 0.002),
            if i % 2 == 0 { RUST } else { RUST.darkened(0.08) },
        );
    }
    b.block(at(0.0, 1.04, 0.0), vec3(0.7, 0.36, 2.0 * HALF_LENGTH - 0.3), UNDERFRAME);
    for i in -4..=4 {
        b.block(at(0.0, 1.11, i as f32 * 1.2), vec3(2.7, 0.18, 0.10), UNDERFRAME);
    }
    add_brake_gear(b);
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    let beam = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, x, y, proud / 2.0), vec3(width, height, proud), color)
    };
    beam(b, 0.0, (SILL_BOTTOM + FLOOR) / 2.0, 2.0 * HALF_LENGTH, FLOOR - SILL_BOTTOM, 0.05, BROWN.darkened(0.04));
    beam(b, 0.0, TOP - 0.05, 2.0 * HALF_LENGTH + 0.04, 0.12, RIB_DEPTH + 0.03, RIB.lightened(0.05));
    for i in -6..=6 {
        // The middle of a door has none.
        if i == -3 || i == 3 {
            continue;
        }
        let along = f32::clamp(i as f32 * PITCH, -HALF_LENGTH + 0.05, HALF_LENGTH - 0.05);
        beam(b, along, (1.04 + TOP) / 2.0, 0.09, TOP - 1.04, RIB_DEPTH, RIB);
    }
    for end in [-1.0, 1.0] {
        // Gusset in the upper corner.
        let corner = end * (HALF_LENGTH - 0.09);
        b.slab_at(
            wall,
            &[vec2(corner, 3.24), vec2(corner - end * 0.26, 3.24), vec2(corner - end * 0.13, 3.06), vec2(corner, 2.88)],
            0.0,
            RIB_DEPTH - 0.01,
            RIB,
            true,
        );
        add_door(b, wall, end * 3.0 * PITCH);
        add_hook(b, side_wall(side, HALF_WIDTH + 0.03), end * 5.0, 1.00);
        // Rings for ropes on the sill.
        for ring in [0.55, 1.6, 4.6, 5.9] {
            beam(b, end * ring, 1.13, 0.035, 0.10, 0.08, METAL);
        }
        b.bar(
            wall.transform_point3(vec3(end * 6.22, 1.55, 0.13)),
            wall.transform_point3(vec3(end * 6.22, 2.35, 0.13)),
            0.028,
            RIB.lightened(0.08),
        );
        for height in [1.55, 2.35] {
            b.bar(
                wall.transform_point3(vec3(end * 6.22, height, 0.0)),
                wall.transform_point3(vec3(end * 6.22, height, 0.14)),
                0.028,
                RIB,
            );
        }
    }
    add_hand_wheel(b, wall, -1.35, 1.0, 0.10);
    // Frame for the label with the destination.
    beam(b, -5.57, 1.52, 0.30, 0.30, 0.02, METAL);
    beam(b, -5.55, 1.53, 0.15, 0.24, 0.026, Color::srgb(0.86, 0.87, 0.88));
}

/// Two leaves held by an upright bar where they meet.
fn add_door(b: &mut ModelBuilder, wall: Affine3A, middle: f32) {
    const WIDTH: f32 = 0.90;
    const BOTTOM: f32 = 1.40;
    const TOP: f32 = 3.08;
    const CENTRE: f32 = (BOTTOM + TOP) / 2.0;
    const TALL: f32 = TOP - BOTTOM;
    let mut beam = |x: f32, y: f32, width: f32, height: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, x, y, proud / 2.0), vec3(width, height, proud), color);
    };
    beam(middle, CENTRE, 2.0 * WIDTH + 0.10, TALL + 0.06, 0.012, GAP);
    for leaf in [-1.0, 1.0] {
        let along = middle + leaf * (WIDTH / 2.0 + 0.02);
        beam(along, CENTRE, WIDTH, TALL, 0.03, BROWN);
        for edge in [-1.0, 1.0] {
            beam(along + edge * (WIDTH / 2.0 - 0.04), CENTRE, 0.08, TALL, 0.055, RIB);
            beam(along, CENTRE + edge * (TALL / 2.0 - 0.04), WIDTH, 0.08, 0.055, RIB);
            // Hinges on the outer edge.
            beam(middle + leaf * (WIDTH + 0.03), CENTRE + edge * 0.58, 0.16, 0.09, 0.075, RIB.darkened(0.15));
        }
        // Handles.
        beam(middle + leaf * 0.10, 2.08, 0.05, 0.42, 0.13, METAL);
    }
    for height in [1.30, 1.62, 2.86, 3.14] {
        beam(middle, height, 0.12, 0.07, 0.12, METAL);
    }
    b.bar(
        wall.transform_point3(vec3(middle, 1.26, 0.09)),
        wall.transform_point3(vec3(middle, 3.18, 0.09)),
        0.05,
        METAL,
    );
    // The sill is deeper under a door.
    b.slab_at(
        wall,
        &[
            vec2(middle - 1.45, SILL_BOTTOM + 0.01),
            vec2(middle + 1.45, SILL_BOTTOM + 0.01),
            vec2(middle + 1.05, 0.90),
            vec2(middle - 1.05, 0.90),
        ],
        0.0,
        0.054,
        RIB,
        true,
    );
}

fn add_end(b: &mut ModelBuilder, end: f32) {
    let place = |right: f32, up: f32, proud: f32| at(right, up, end * (HALF_LENGTH + proud));
    let beam = |b: &mut ModelBuilder, right: f32, up: f32, width: f32, height: f32, proud: f32, color: Color| {
        b.block(place(right, up, proud / 2.0), vec3(width, height, proud), color)
    };
    beam(b, 0.0, TOP - 0.05, 2.0 * HALF_WIDTH + 0.2, 0.12, 0.11, RIB.lightened(0.05));
    for post in [-HALF_WIDTH + 0.05, -0.48, 0.48, HALF_WIDTH - 0.05] {
        beam(b, post, (FLOOR + TOP) / 2.0, 0.09, TOP - FLOOR, 0.09, RIB);
    }
    beam(b, 0.0, 2.12, 2.0 * HALF_WIDTH, 0.08, 0.10, RIB);
    beam(b, 0.0, 2.98, 2.0 * HALF_WIDTH, 0.05, 0.13, RIB);
    beam(b, 0.0, 1.30, 2.0 * HALF_WIDTH, 0.10, 0.14, RIB);
    for side in [-1.0, 1.0] {
        // Hinges of the flap and rungs to climb.
        beam(b, side * 1.32, 3.02, 0.12, 0.20, 0.17, METAL);
        for height in [1.65, 2.40, 2.72] {
            b.bar(place(side * 0.62, height, 0.12), place(side * 1.20, height, 0.12), 0.028, RIB.lightened(0.1));
        }
    }
    b.slab_at(
        end_wall(end, HALF_LENGTH),
        &[vec2(-0.09, 2.52), vec2(0.09, 2.52), vec2(0.045, 2.60), vec2(0.0, 2.68)],
        0.0,
        0.02,
        Color::srgb(0.93, 0.69, 0.09),
        true,
    );
    add_end_gear(b, end, HALF_LENGTH, LENGTH / 2.0, RIB);
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.86);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        let write = |b: &mut ModelBuilder, text: &str, x: f32, y: f32, height: f32, proud: f32| {
            b.write(facing(wall.transform_point3(vec3(x, y, proud)), aside(side)), text, height, CREAM, NARROW.left())
        };
        for (text, height) in [("31  RIV", 2.13), ("54  CZ-ČDC", 1.95), ("5958 691-5", 1.76), ("Eas-u", 1.57)] {
            write(b, text, -5.23, height, 0.155, 0.012);
        }
        for (text, y, height) in [
            ("        A     B     C", 2.60, 0.08),
            ("S    42,0  50,0  57,0", 2.51, 0.08),
            ("120        0,0 t", 2.42, 0.08),
            ("35,5 m²  72,0 m³", 2.16, 0.08),
            ("21 960 kg", 1.86, 0.08),
            ("23,0 t", 1.77, 0.08),
            ("14,04 m", 1.57, 0.08),
        ] {
            write(b, text, -6.15, y, height, 0.012);
        }
        write(b, "31 54 5958 691-5", -5.95, 1.18, 0.08, 0.055);
        write(b, "|← 9,00 m →|", -0.45, 1.18, 0.08, 0.055);
        write(b, "UIC", 5.75, 1.78, 0.13, 0.012);
    }
}
