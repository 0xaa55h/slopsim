//! What modern electric locomotives have in common: pantographs, bogies and what is at their ends. Heights are above
//! the rail top; `half` is half the length over buffers.

use crate::model_builder::{ModelBuilder, at, end_wall, rounded_rect};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{vec2, vec3};
use sim::tracks::{RAIL_TOP, WIRE_HEIGHT};

/// Of the roof that the pantographs stand on.
pub const DECK_TOP: f32 = 3.70;
const WHEEL_RADIUS: f32 = 0.625;
const WHEEL_CENTRE: f32 = 0.75;

pub const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
pub const FRAME: Color = Color::srgb(0.27, 0.27, 0.27);
pub const UNDERFRAME: Color = Color::srgb(0.20, 0.20, 0.20);
pub const STEEL: Color = Color::srgb(0.46, 0.46, 0.46);
pub const BRIGHT: Color = Color::srgb(0.66, 0.68, 0.70);
pub const YELLOW: Color = Color::srgb(0.95, 0.68, 0.10);
pub const RED: Color = Color::srgb(0.80, 0.08, 0.09);
pub const INSULATOR: Color = Color::srgb(0.36, 0.36, 0.37);

/// A buffer with a wide plate, under a step.
pub fn add_buffer(b: &mut ModelBuilder, end: f32, side: f32, half: f32, step: Color) {
    let across = 0.875;
    let height = 1.05;
    b.block(at(side * across, height - 0.02, end * (half - 0.47)), vec3(0.62, 0.56, 0.28), step);
    b.block(at(side * 0.96, 1.33, end * (half - 0.37)), vec3(0.66, 0.11, 0.38), step);
    b.cylinder(
        at(side * across, height, end * (half - 0.39)),
        at(side * across, height, end * (half - 0.19)),
        0.14,
        12,
        UNDERFRAME,
    );
    b.cylinder(
        at(side * across, height, end * (half - 0.19)),
        at(side * across, height, end * (half - 0.04)),
        0.10,
        12,
        STEEL,
    );
    b.slab_at(
        end_wall(end, 0.0),
        &rounded_rect(0.06, vec2(side * across, height), vec2(0.55, 0.36)),
        half - 0.06,
        half,
        BLACK,
        true,
    );
}

/// Half of a snow plough: blades on a grey plate, the outer ones swept back.
pub fn add_plough(b: &mut ModelBuilder, end: f32, side: f32, half: f32, color_of_blades: Color) {
    let blade = |right: f32, up: f32| {
        at(side * right, up, end * (half - 0.71 - f32::max(0.0, right - 0.45) * 0.55 + (0.5 - up) * 0.25))
    };
    let plate = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, high: f32, proud: f32, color: Color| {
        let shift = at(0.0, 0.0, end * proud);
        b.face(
            [blade(from, low) + shift, blade(to, low) + shift, blade(to, high) + shift, blade(from, high) + shift],
            at(0.0, 0.0, end),
            color,
        );
        b.face([blade(from, low), blade(to, low), blade(to, high), blade(from, high)], at(0.0, 0.0, -end), UNDERFRAME);
    };
    plate(b, 0.0, 0.45, 0.30, 0.56, 0.0, UNDERFRAME);
    plate(b, 0.45, 1.15, 0.30, 0.60, 0.0, UNDERFRAME);
    plate(b, 0.0, 0.13, 0.25, 0.45, 0.02, color_of_blades);
    plate(b, 0.50, 0.93, 0.24, 0.50, 0.02, color_of_blades);
}

/// Brake hoses with their taps.
pub fn add_hoses(b: &mut ModelBuilder, end: f32, side: f32, half: f32) {
    for (along, tap) in [(0.42, RED), (0.58, YELLOW)] {
        b.bar(at(side * along, 1.08, end * (half - 0.59)), at(side * along, 1.02, end * (half - 0.41)), 0.08, tap);
        b.bar(
            at(side * along, 1.02, end * (half - 0.43)),
            at(side * (along + 0.02), 0.62, end * (half - 0.37)),
            0.045,
            BLACK,
        );
        b.bar(
            at(side * (along + 0.02), 0.64, end * (half - 0.37)),
            at(side * (along + 0.03), 0.56, end * (half - 0.39)),
            0.06,
            tap,
        );
    }
}

pub fn add_coupling(b: &mut ModelBuilder, end: f32, half: f32) {
    b.block(at(0.0, 1.03, end * (half - 0.51)), vec3(1.1, 0.34, 0.10), UNDERFRAME);
    b.block(at(0.0, 1.02, end * (half - 0.36)), vec3(0.07, 0.16, 0.30), UNDERFRAME.lightened(0.08));
    b.bar(at(0.0, 0.97, end * (half - 0.29)), at(0.0, 0.50, end * (half - 0.37)), 0.06, UNDERFRAME.lightened(0.08));
    b.block(at(0.0, 0.72, end * (half - 0.74)), vec3(2.1, 0.5, 0.2), UNDERFRAME);
}

/// A pantograph whose knee points forward (1) or back (-1).
pub fn add_pantograph(b: &mut ModelBuilder, hinge: f32, way: f32, raised: bool, color: Color) {
    // Folded it stays within the locomotive's 4.248 m, raised it touches the wire.
    let head_height = if raised { WIRE_HEIGHT - RAIL_TOP - 0.03 } else { 4.21 };
    let base_height = 3.94;
    let lower_arm = 1.68;
    let upper_arm = 1.95;
    let foot = at(0.0, base_height, hinge);
    let mut knee = at(0.0, 4.09, hinge + way * 1.66);
    let mut head = at(0.0, head_height, hinge - way * 0.22);
    if raised {
        let rise = head_height - base_height;
        let along = (lower_arm * lower_arm - upper_arm * upper_arm + rise * rise) / (2.0 * rise);
        let sideways = f32::sqrt(f32::max(0.0, lower_arm * lower_arm - along * along));
        knee = at(0.0, base_height + along, hinge + way * sideways);
        head = at(0.0, head_height, hinge);
    }
    let middle = hinge + way * 0.20;
    for side in [-1.0, 1.0] {
        for spot in [-0.42, 0.42] {
            b.cylinder(
                at(side * 0.52, DECK_TOP, middle + spot),
                at(side * 0.52, 3.88, middle + spot),
                0.06,
                8,
                INSULATOR,
            );
        }
        b.bar(at(side * 0.52, 3.92, middle - 0.52), at(side * 0.52, 3.92, middle + 0.52), 0.09, color);
        b.bar(knee + vec3(side * 0.06, 0.0, 0.0), head + vec3(side * 0.34, -0.05, 0.0), 0.035, BRIGHT);
    }
    for spot in [-0.42, -0.2, 0.42] {
        b.bar(at(-0.52, 3.92, middle + spot), at(0.52, 3.92, middle + spot), 0.07, color);
    }
    b.bar(foot, knee, 0.10, color);
    // The rod that keeps the upper arm at its angle.
    b.bar(foot + at(0.0, -0.04, way * 0.35), knee + at(0.0, -0.10, way * 0.10), 0.03, BRIGHT);
    for spot in [-0.15, 0.15] {
        let strip = head + at(0.0, 0.0, spot);
        b.bar(strip + vec3(-0.52, 0.0, 0.0), strip + vec3(0.52, 0.0, 0.0), 0.045, BLACK);
        for side in [-1.0, 1.0] {
            b.bar(strip + vec3(side * 0.52, 0.0, 0.0), strip + vec3(side * 0.74, -0.07, 0.0), 0.03, STEEL);
            b.bar(strip + vec3(side * 0.74, -0.07, 0.0), strip + vec3(side * 0.87, -0.24, 0.0), 0.03, STEEL);
        }
    }
}

pub fn build_bogie(b: &mut ModelBuilder, axle_spacing: f32) {
    for side in [-1.0, 1.0] {
        // The frame dips between the wheels.
        for end in [-1.0, 1.0] {
            b.block(at(side * 1.06, 0.88, end * 1.45), vec3(0.18, 0.14, 1.5), UNDERFRAME);
            b.face(
                [
                    at(side * 1.16, 0.94, end * 0.72),
                    at(side * 1.16, 0.36, end * 0.42),
                    at(side * 1.16, 0.36, 0.0),
                    at(side * 1.16, 0.94, 0.0),
                ],
                at(side, 0.0, 0.0),
                FRAME,
            );
            b.face(
                [
                    at(side * 0.98, 0.94, end * 0.72),
                    at(side * 0.98, 0.36, end * 0.42),
                    at(side * 1.16, 0.36, end * 0.42),
                    at(side * 1.16, 0.94, end * 0.72),
                ],
                at(0.0, 0.0, end),
                UNDERFRAME,
            );
        }
        b.block(at(side * 1.07, 0.36, 0.0), vec3(0.18, 0.03, 0.84), UNDERFRAME);
        // Springs carrying the body, and the dampers.
        for along in [-0.22, 0.22] {
            for coil in 0..3 {
                b.cylinder(
                    at(side * 1.06, 0.80 + coil as f32 * 0.065, along),
                    at(side * 1.06, 0.84 + coil as f32 * 0.065, along),
                    0.17,
                    12,
                    STEEL,
                );
            }
        }
        b.cylinder(at(side * 1.26, 0.40, -0.50), at(side * 1.26, 0.78, -0.50), 0.05, 10, UNDERFRAME.lightened(0.08));
        b.cylinder(at(side * 1.26, 0.78, -0.50), at(side * 1.26, 0.95, -0.50), 0.03, 8, STEEL);
        b.cylinder(at(side * 1.27, 0.66, -0.20), at(side * 1.27, 0.74, 0.42), 0.055, 10, UNDERFRAME.lightened(0.08));
        b.cylinder(at(side * 1.27, 0.74, 0.42), at(side * 1.27, 0.77, 0.68), 0.03, 8, BRIGHT);
        b.block(at(side * 1.20, 0.84, 0.75), vec3(0.24, 0.26, 0.12), FRAME);
        for axle in [-1.0, 1.0] {
            let along = axle * axle_spacing / 2.0;
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.07), WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                WHEEL_RADIUS,
                28,
                STEEL,
            );
            // Brake discs on the wheels.
            b.cylinder(
                at(side * WHEEL_CENTRE, WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.085), WHEEL_RADIUS, along),
                WHEEL_RADIUS - 0.10,
                28,
                UNDERFRAME.lightened(0.06),
            );
            b.cylinder(
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                at(side * 1.05, WHEEL_RADIUS, along),
                0.14,
                12,
                STEEL,
            );
            // Axle box between two springs.
            b.block(at(side * 1.08, 0.60, along), vec3(0.22, 0.22, 0.86), UNDERFRAME);
            b.tipped_cylinder(
                at(side * 1.05, WHEEL_RADIUS, along),
                at(side * 1.25, WHEEL_RADIUS, along),
                0.16,
                14,
                FRAME,
                FRAME.lightened(0.06),
                false,
            );
            for spring in [-0.33, 0.33] {
                for coil in 0..3 {
                    b.cylinder(
                        at(side * 1.10, 0.71 + coil as f32 * 0.05, along + spring),
                        at(side * 1.10, 0.74 + coil as f32 * 0.05, along + spring),
                        0.12,
                        10,
                        STEEL,
                    );
                }
            }
        }
    }
    for axle in [-1.0, 1.0] {
        let along = axle * axle_spacing / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.10, 12, STEEL);
        b.block(at(0.0, 0.64, along - axle * 0.55), vec3(1.2, 0.58, 0.75), UNDERFRAME);
    }
    b.block(at(0.0, 0.76, 0.0), vec3(2.0, 0.26, 0.7), UNDERFRAME);
}
