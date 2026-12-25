//! What shunting locomotives and light railcars have in common: bogies, gear on the ends, louvres, railings, lamps.
//! Heights are above the rail top.

use crate::model_builder::{ModelBuilder, at, moved, side_wall};
use crate::tones::Tones;
use crate::vehicles::steps;
use bevy::color::Color;
use glam::{Affine3A, Vec3, vec2, vec3};
use sim::math::round_to_int;

use sim::tracks::{RAIL_TOP, WIRE_HEIGHT};

const WHEEL_CENTRE: f32 = 0.75;
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const DARK: Color = Color::srgb(0.17, 0.17, 0.17);
const STEEL: Color = Color::srgb(0.44, 0.43, 0.42);
const RED: Color = Color::srgb(0.78, 0.13, 0.12);
const YELLOW: Color = Color::srgb(0.93, 0.70, 0.10);
const INSULATOR: Color = Color::srgb(0.36, 0.24, 0.20);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const UNLIT: Color = Color::srgb(0.62, 0.64, 0.64);
const TAIL_LIT: Color = Color::srgb(0.95, 0.10, 0.08);
const TAIL_UNLIT: Color = Color::srgb(0.42, 0.10, 0.09);
/// Two axles in a frame of heavy plates, lower in the middle.
pub fn build_bogie(b: &mut ModelBuilder, axle_spacing: f32, radius: f32, frame: Color) {
    let half = axle_spacing / 2.0;
    let reach = half + 0.52;
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, 1.10);
        b.slab_at(
            wall,
            &[
                vec2(-reach, 0.90),
                vec2(reach, 0.90),
                vec2(reach, 0.76),
                vec2(half * 0.45, 0.40),
                vec2(-half * 0.45, 0.40),
                vec2(-reach, 0.76),
            ],
            -0.06,
            0.06,
            frame,
            true,
        );
        b.block(at(side * 1.10, 0.91, 0.0), vec3(0.22, 0.04, 2.0 * reach), frame.darkened(0.15));
        for end in [-1.0, 1.0] {
            let along = end * half;
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.07), radius, along),
                at(side * (WHEEL_CENTRE + 0.07), radius, along),
                radius,
                24,
                STEEL,
            );
            b.cylinder(
                at(side * WHEEL_CENTRE, radius, along),
                at(side * (WHEEL_CENTRE + 0.075), radius, along),
                radius - 0.08,
                24,
                DARK,
            );
            b.tipped_cylinder(
                at(side * (WHEEL_CENTRE + 0.07), radius, along),
                at(side * 1.23, radius, along),
                0.17,
                14,
                DARK,
                STEEL.darkened(0.2),
                false,
            );
            b.block(at(side * 1.12, radius - 0.02, along), vec3(0.18, 0.30, 0.42), DARK);
            for spring in [-0.31, 0.31] {
                for coil in 0..4 {
                    b.cylinder(
                        at(side * 1.13, radius - 0.12 + coil as f32 * 0.08, along + spring),
                        at(side * 1.13, radius - 0.075 + coil as f32 * 0.08, along + spring),
                        0.09,
                        10,
                        STEEL,
                    );
                }
            }
            // Springs under the body, and the bolts of the brake.
            for spring in [0.28, 0.62] {
                b.cylinder(at(side * 1.10, 0.90, end * spring), at(side * 1.10, 1.20, end * spring), 0.13, 12, DARK);
            }
            b.cylinder(
                wall.transform_point3(vec3(end * 0.42, 0.56, 0.05)),
                wall.transform_point3(vec3(end * 0.42, 0.56, 0.09)),
                0.07,
                12,
                frame.darkened(0.35),
            );
        }
    }
    for end in [-1.0, 1.0] {
        b.cylinder(at(-WHEEL_CENTRE, radius, end * half), at(WHEEL_CENTRE, radius, end * half), 0.09, 12, STEEL);
        b.block(at(0.0, 0.55, end * (half - 0.45)), vec3(1.1, 0.5, 0.65), DARK);
    }
    b.block(at(0.0, 0.74, 0.0), vec3(2.1, 0.26, 0.6), DARK);
}

/// Buffers, coupling and hoses on the outside of a headstock.
pub fn add_end_gear(
    b: &mut ModelBuilder,
    end: f32,
    half_frame: f32,
    half_length: f32,
    height: f32,
    edge: Option<Color>,
) {
    let place = |right: f32, up: f32, along: f32| at(right, up, end * along);
    for side in [-1.0, 1.0] {
        const ACROSS: f32 = 0.875;
        b.block(place(side * ACROSS, height, half_frame + 0.02), vec3(0.40, 0.36, 0.04), BLACK);
        b.cylinder(
            place(side * ACROSS, height, half_frame),
            place(side * ACROSS, height, half_length - 0.26),
            0.13,
            12,
            DARK,
        );
        b.cylinder(
            place(side * ACROSS, height, half_length - 0.26),
            place(side * ACROSS, height, half_length - 0.06),
            0.09,
            12,
            STEEL,
        );
        if let Some(white) = edge {
            b.block(place(side * ACROSS, height, half_length - 0.045), vec3(0.62, 0.40, 0.05), white);
        }
        b.block(
            place(side * ACROSS, height, half_length - 0.03),
            if edge.is_none() { vec3(0.60, 0.38, 0.06) } else { vec3(0.52, 0.30, 0.06) },
            BLACK,
        );
        for (spot, tap) in [(0.30, RED), (0.46, YELLOW)] {
            b.bar(
                place(side * spot, height + 0.10, half_frame),
                place(side * spot, height + 0.05, half_frame + 0.17),
                0.06,
                tap,
            );
            b.bar(
                place(side * spot, height + 0.05, half_frame + 0.16),
                place(side * (spot + 0.05), height - 0.38, half_frame + 0.24),
                0.045,
                BLACK,
            );
            b.bar(
                place(side * (spot + 0.05), height - 0.38, half_frame + 0.24),
                place(side * (spot + 0.12), height - 0.30, half_frame + 0.05),
                0.045,
                BLACK,
            );
        }
    }
    b.block(place(0.0, height - 0.02, half_frame + 0.03), vec3(0.40, 0.32, 0.06), BLACK);
    b.block(place(0.0, height - 0.02, half_frame + 0.22), vec3(0.09, 0.18, 0.40), STEEL);
    b.bar(place(0.0, height - 0.06, half_frame + 0.24), place(0.0, height - 0.52, half_frame + 0.18), 0.07, DARK);
}

/// A panel of slats on a wall, around a place on it.
pub fn add_louvre(b: &mut ModelBuilder, place: Affine3A, width: f32, height: f32, color: Color) {
    let mut beam = |up: f32, tall: f32, front: f32, paint: Color| {
        b.block_at(moved(place, 0.0, up, front / 2.0), vec3(width, tall, front), paint);
    };
    beam(0.0, height, 0.012, color.darkened(0.55));
    let slats = round_to_int(height / 0.085).max(2);
    let pitch = height / slats as f32;
    for i in 0..slats {
        beam((i as f32 + 0.5) * pitch - height / 2.0, pitch * 0.55, 0.035, color);
    }
}

/// A rail through these points.
pub fn add_rail(b: &mut ModelBuilder, color: Color, points: &[Vec3]) {
    for ends in points.windows(2) {
        b.bar(ends[0], ends[1], 0.036, color);
    }
}

/// A lamp on a wall: white ones shine at the front and red ones at the rear.
pub fn add_lamp(b: &mut ModelBuilder, wall: Affine3A, end: f32, x: f32, y: f32, radius: f32, is_tail: bool) {
    let is_lit = is_tail == (end < 0.0);
    let colour = match (is_tail, is_lit) {
        (true, true) => TAIL_LIT,
        (true, false) => TAIL_UNLIT,
        (false, true) => LIT,
        (false, false) => UNLIT,
    };
    b.cylinder(wall.transform_point3(vec3(x, y, -0.03)), wall.transform_point3(vec3(x, y, 0.05)), radius, 16, BLACK);
    b.tipped_cylinder(
        wall.transform_point3(vec3(x, y, 0.0)),
        wall.transform_point3(vec3(x, y, 0.06)),
        radius * 0.76,
        16,
        BLACK,
        colour,
        is_lit,
    );
}

/// Steps between two sides, seen from beside the locomotive.
pub fn add_steps(
    b: &mut ModelBuilder,
    side: f32,
    along: f32,
    width: f32,
    treads: &[f32],
    [frame, edge]: [Color; 2],
    half_width: f32,
) {
    for spot in [along - width / 2.0, along + width / 2.0] {
        b.block(
            at(side * (half_width - 0.10), (treads[0] + 1.2) / 2.0, spot),
            vec3(0.24, 1.24 - treads[0], 0.03),
            frame,
        );
    }
    for &tread in treads {
        b.block(at(side * (half_width - 0.10), tread, along), vec3(0.24, 0.035, width), STEEL);
        b.block(at(side * (half_width + 0.025), tread, along), vec3(0.015, 0.045, width), edge);
    }
}

/// A pantograph on insulators with its hinge at a place, folded over the roof the other way or raised to the wire.
pub fn add_pantograph(b: &mut ModelBuilder, raised: bool, roof: f32, hinge: f32, color: Color) {
    const LOWER_ARM: f32 = 1.55;
    const UPPER_ARM: f32 = 1.70;
    let base_height = roof + 0.24;
    let head_height = if raised { WIRE_HEIGHT - RAIL_TOP - 0.03 } else { base_height + 0.30 };
    let foot = at(0.0, base_height, hinge);
    let mut knee = at(0.0, base_height + 0.16, hinge - 1.54);
    let mut head = at(0.0, head_height, hinge + 0.12);
    if raised {
        let rise = head_height - base_height;
        let along = (LOWER_ARM * LOWER_ARM - UPPER_ARM * UPPER_ARM + rise * rise) / (2.0 * rise);
        knee = at(0.0, base_height + along, hinge - f32::sqrt(f32::max(0.0, LOWER_ARM * LOWER_ARM - along * along)));
        head = at(0.0, head_height, hinge);
    }
    for side in [-1.0, 1.0] {
        for spot in [0.10, -1.0] {
            add_insulator(b, side * 0.5, roof, roof + 0.20, hinge + spot);
        }
        b.bar(at(side * 0.5, base_height, hinge + 0.2), at(side * 0.5, base_height, hinge - 1.1), 0.07, color);
        b.bar(knee + vec3(side * 0.08, 0.0, 0.0), head + vec3(side * 0.32, -0.05, 0.0), 0.04, color);
    }
    for spot in [0.0, -1.0] {
        b.bar(at(-0.5, base_height, hinge + spot), at(0.5, base_height, hinge + spot), 0.07, color);
    }
    b.bar(foot, knee, 0.10, color);
    for spot in [-0.14, 0.14] {
        let strip = head + at(0.0, 0.0, spot);
        b.bar(strip + vec3(-0.55, 0.0, 0.0), strip + vec3(0.55, 0.0, 0.0), 0.045, BLACK);
        for side in [-1.0, 1.0] {
            b.bar(strip + vec3(side * 0.55, 0.0, 0.0), strip + vec3(side * 0.88, -0.24, 0.0), 0.035, color);
        }
    }
}

pub fn add_insulator(b: &mut ModelBuilder, across: f32, bottom: f32, top: f32, along: f32) {
    b.cylinder(at(across, bottom, along), at(across, top, along), 0.05, 8, INSULATOR);
    for rib in steps(bottom + 0.04, 0.055, top - 0.02) {
        b.cylinder(at(across, rib, along), at(across, rib + 0.02, along), 0.085, 10, INSULATOR);
    }
}
