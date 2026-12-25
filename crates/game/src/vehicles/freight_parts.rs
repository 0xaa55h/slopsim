//! What freight wagons have in common: the bogie Y25 with axles 1.8 m apart and wheels of 0.92 m, the gear on
//! their ends, hooks and the wheel of the hand brake. Heights are above the rail top.

use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Affine3A, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::LazyLock;

const AXLE_SPACING: f32 = 1.8;
const WHEEL_RADIUS: f32 = 0.46;
const WHEEL_CENTRE: f32 = 0.75;
const BUFFER_HEIGHT: f32 = 1.05;
const DARK: Color = Color::srgb(0.13, 0.13, 0.135);
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const CAST: Color = Color::srgb(0.22, 0.21, 0.205);
const STEEL: Color = Color::srgb(0.40, 0.39, 0.38);
const YELLOW: Color = Color::srgb(0.93, 0.69, 0.09);
const RED: Color = Color::srgb(0.76, 0.15, 0.14);

pub static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, 1.02);
        // The side frame hangs down between the axles.
        b.block(at(side * 1.02, 0.83, 0.0), vec3(0.14, 0.10, 2.55), DARK);
        b.slab_at(
            wall,
            &[
                vec2(-0.62, 0.82),
                vec2(0.62, 0.82),
                vec2(0.58, 0.68),
                vec2(0.30, 0.46),
                vec2(-0.30, 0.46),
                vec2(-0.58, 0.68),
            ],
            -0.05,
            0.05,
            DARK,
            true,
        );
        for half in [-1.0, 1.0] {
            b.slab_at(wall, &rounded_rect(0.03, vec2(half * 0.20, 0.66), vec2(0.30, 0.16)), 0.0, 0.055, BLACK, true);
        }
        b.bar(
            wall.transform_point3(vec3(-0.30, 0.46, 0.05)),
            wall.transform_point3(vec3(0.30, 0.46, 0.05)),
            0.05,
            CAST,
        );
        for end in [-1.0, 1.0] {
            b.bar(
                wall.transform_point3(vec3(end * 0.30, 0.46, 0.05)),
                wall.transform_point3(vec3(end * 0.60, 0.72, 0.05)),
                0.05,
                CAST,
            );
            let along = end * AXLE_SPACING / 2.0;
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.065), WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.065), WHEEL_RADIUS, along),
                WHEEL_RADIUS,
                24,
                STEEL,
            );
            b.cylinder(
                at(side * WHEEL_CENTRE, WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                WHEEL_RADIUS - 0.07,
                24,
                DARK,
            );
            // Axle box on a cradle between two pairs of springs, one inside the other.
            b.block(at(side * 1.03, 0.50, along), vec3(0.22, 0.30, 0.30), CAST);
            b.tipped_cylinder(
                at(side * 1.03, WHEEL_RADIUS, along),
                at(side * 1.17, WHEEL_RADIUS, along),
                0.115,
                14,
                CAST,
                STEEL,
                false,
            );
            b.block(at(side * 1.03, 0.31, along), vec3(0.20, 0.05, 0.80), CAST);
            b.bar(at(side * 1.05, 0.62, along), at(side * 1.05, 0.86, along), 0.07, CAST);
            for spring in [-0.28, 0.28] {
                b.cylinder(
                    at(side * 1.03, 0.33, along + spring),
                    at(side * 1.03, 0.78, along + spring),
                    0.055,
                    8,
                    BLACK,
                );
                for coil in 0..5 {
                    b.cylinder(
                        at(side * 1.03, 0.35 + coil as f32 * 0.082, along + spring),
                        at(side * 1.03, 0.39 + coil as f32 * 0.082, along + spring),
                        0.105,
                        10,
                        STEEL,
                    );
                }
            }
            // Brake blocks on both sides of the wheel.
            for block in [-1.0, 1.0] {
                b.block(at(side * WHEEL_CENTRE, 0.50, along + block * 0.49), vec3(0.09, 0.28, 0.06), CAST);
            }
        }
    }
    for end in [-1.0, 1.0] {
        let along = end * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.08, 12, STEEL);
        b.block(at(0.0, 0.82, end * 1.24), vec3(2.0, 0.10, 0.08), DARK);
    }
    b.block(at(0.0, 0.72, 0.0), vec3(2.0, 0.26, 0.36), DARK);
}

/// Headstock with buffers, coupling, brake pipe and the steps of the shunter. The end is where the headstock stands.
pub fn add_end_gear(b: &mut ModelBuilder, end: f32, half_end: f32, half_length: f32, headstock: Color) {
    let place = |right: f32, up: f32, out: f32| at(right, up, end * (half_end + out));
    b.block(place(0.0, 1.06, -0.06), vec3(2.7, 0.34, 0.12), headstock);
    let reach = half_length - half_end;
    for side in [-1.0, 1.0] {
        const ACROSS: f32 = 0.875;
        b.block(place(side * ACROSS, BUFFER_HEIGHT, 0.02), vec3(0.38, 0.32, 0.04), DARK);
        b.cylinder(
            place(side * ACROSS, BUFFER_HEIGHT, 0.0),
            place(side * ACROSS, BUFFER_HEIGHT, reach * 0.62),
            0.13,
            12,
            DARK,
        );
        b.cylinder(
            place(side * ACROSS, BUFFER_HEIGHT, reach * 0.62),
            place(side * ACROSS, BUFFER_HEIGHT, reach - 0.05),
            0.10,
            12,
            STEEL,
        );
        b.cylinder(
            place(side * ACROSS, BUFFER_HEIGHT, reach - 0.05),
            place(side * ACROSS, BUFFER_HEIGHT, reach),
            0.225,
            18,
            DARK,
        );
        // Step and handle under the corner.
        for along in [1.08, 1.36] {
            b.bar(place(side * along, 0.90, -0.12), place(side * along, 0.50, -0.12), 0.035, DARK);
        }
        b.block(place(side * 1.22, 0.50, -0.12), vec3(0.32, 0.03, 0.22), STEEL);
        b.bar(place(side * 0.45, 0.86, 0.12), place(side * 1.05, 0.86, 0.12), 0.03, DARK);
        // Brake hoses.
        b.bar(place(side * 0.32, 0.96, 0.0), place(side * 0.34, 0.88, 0.20), 0.06, RED);
        b.bar(place(side * 0.34, 0.88, 0.20), place(side * 0.36, 0.52, 0.24), 0.045, BLACK);
        b.bar(place(side * 0.36, 0.52, 0.24), place(side * 0.20, 0.60, 0.24), 0.045, BLACK);
    }
    // Hook with the screw coupling hanging down.
    b.block(place(0.0, 1.02, 0.14), vec3(0.07, 0.16, 0.30), STEEL);
    b.bar(place(0.0, 0.97, 0.22), place(0.0, 0.52, 0.14), 0.06, CAST);
}

/// The wheel of the hand brake, standing out from a wall.
pub fn add_hand_wheel(b: &mut ModelBuilder, wall: Affine3A, along: f32, height: f32, proud: f32) {
    const RADIUS: f32 = 0.23;
    const PIECES: i32 = 16;
    let rim = |turn: f32, size: f32| {
        let (sin, cos) = turn.sin_cos();
        wall.transform_point3(vec3(along + cos * size, height + sin * size, proud))
    };
    for i in 0..PIECES {
        let [from, to] = [i, i + 1].map(|i| rim(TAU * i as f32 / PIECES as f32, RADIUS));
        b.bar(from, to, 0.035, RED);
    }
    for i in 0..3 {
        let turn = FRAC_PI_2 + TAU * i as f32 / 3.0;
        b.bar(rim(turn, 0.0), rim(turn, RADIUS), 0.035, RED);
    }
    b.cylinder(
        wall.transform_point3(vec3(along, height, proud - 0.35)),
        wall.transform_point3(vec3(along, height, proud + 0.03)),
        0.04,
        8,
        RED,
    );
}

/// A yellow hook for a rope or a crane.
pub fn add_hook(b: &mut ModelBuilder, wall: Affine3A, along: f32, height: f32) {
    let patch = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, tall: f32| {
        b.slab_at(wall, &rounded_rect(0.015, vec2(along + x, height + y), vec2(width, tall)), 0.0, 0.07, YELLOW, true)
    };
    patch(b, 0.0, 0.05, 0.09, 0.18);
    patch(b, 0.0, -0.05, 0.26, 0.05);
    for way in [-1.0, 1.0] {
        patch(b, way * 0.115, -0.015, 0.04, 0.09);
    }
}

/// Brake gear under the floor, between the bogies.
pub fn add_brake_gear(b: &mut ModelBuilder) {
    b.cylinder(at(-0.55, 0.72, 0.5), at(-0.55, 0.72, 1.5), 0.20, 14, CAST);
    b.cylinder(at(0.45, 0.74, -0.9), at(0.45, 0.74, -0.35), 0.17, 14, DARK.lightened(0.05));
    b.bar(at(0.45, 0.72, -0.35), at(0.10, 0.66, 0.3), 0.05, STEEL);
    for end in [-1.0, 1.0] {
        b.bar(at(0.10, 0.66, end * 0.3), at(0.05, 0.60, end * 3.4), 0.045, STEEL);
    }
    b.bar(at(-0.9, 0.66, 0.1), at(0.9, 0.66, 0.1), 0.06, DARK);
}
