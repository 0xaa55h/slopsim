//! Tank wagon Zacns of ČD Cargo for 98 m³ of oil products. Heights are above the rail top. 16.4 m over buffers, pivots 11.36 m
//! apart, a tank of 3 m across and 14.46 m long that slopes by one degree to its middle and 4.285 m of height are
//! from a dimensioned drawing; colours and lettering are after a picture of a model.

use crate::lettering::Style;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{LoadModel, VehicleModel, cargo_logo, steps};
use bevy::color::Color;
use glam::{Affine3A, Vec3, vec2, vec3};
use std::f32::consts::TAU;

use super::freight_parts::{BOGIE, add_end_gear, add_hook};

const LENGTH: f32 = 16.40;
const HALF_FRAME: f32 = 7.58;
const HALF_WIDTH: f32 = 1.20;
const FRAME_TOP: f32 = 1.20;
const RADIUS: f32 = 1.5;
/// Of the middle line of the tank, halfway along it.
const CENTRE: f32 = 2.66;
/// How much that rises for each metre towards the ends.
const SLOPE: f32 = 0.0105;
/// From the middle to the dished end: metres along and shares of the radius.
const HEAD: [(f32, f32); 7] =
    [(6.55, 1.0), (6.85, 0.975), (7.02, 0.91), (7.13, 0.80), (7.19, 0.62), (7.22, 0.35), (7.23, 0.0)];
const HOOPS: [f32; 3] = [1.01, 2.88, 4.73];
const BLUE: Color = Color::srgb_u8(0x3c, 0x7f, 0xc8);
const DARK_BLUE: Color = Color::srgb_u8(0x26, 0x30, 0x60);
const BLACK: Color = Color::srgb(0.115, 0.115, 0.125);
const CAST: Color = Color::srgb(0.20, 0.20, 0.21);
const GREY: Color = Color::srgb(0.60, 0.62, 0.64);
const YELLOW: Color = Color::srgb(0.95, 0.76, 0.10);
const WHITE: Color = Color::srgb(0.90, 0.91, 0.92);

pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        add_tank(b);
        add_frame(b);
        add_walkway(b);
        for side in [-1.0, 1.0] {
            add_signs(b, side);
        }
    });
    // Nobody sees from outside how full it is.
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: None,
        load: Some(LoadModel { empty: Vec::new(), full: Vec::new() }),
    }
}

/// A part of the tank between two places along it, each with its radius.
fn add_ring(b: &mut ModelBuilder, (from, inner): (f32, f32), (to, outer): (f32, f32), color: Color) {
    const PIECES: i32 = 40;
    for i in 0..PIECES {
        let [here, next] = [i, i + 1].map(|i| TAU * i as f32 / PIECES as f32);
        let point = |turn: f32, along: f32, radius: f32| {
            at(turn.cos() * radius, CENTRE + SLOPE * along.abs() + turn.sin() * radius, along)
        };
        let turn = (here + next) / 2.0;
        let slant = (inner - outer) / (to - from);
        let outward = at(turn.cos(), turn.sin(), slant).normalize();
        b.face(
            [point(here, from, inner), point(next, from, inner), point(next, to, outer), point(here, to, outer)],
            outward,
            color,
        );
    }
}

fn add_tank(b: &mut ModelBuilder) {
    for end in [-1.0, 1.0] {
        let mut ring = |from: (f32, f32), to: (f32, f32), color: Color| {
            let ends = [from, to].map(|(along, radius)| (end * along, radius));
            if end > 0.0 { add_ring(b, ends[0], ends[1], color) } else { add_ring(b, ends[1], ends[0], color) }
        };
        ring((0.0, RADIUS), (HEAD[0].0, RADIUS), BLUE);
        for ends in HEAD.windows(2) {
            let [from, to] = [ends[0], ends[1]].map(|(along, share)| (along, share * RADIUS));
            ring(from, to, BLUE);
        }
        for hoop in HOOPS {
            const HEIGHT: f32 = 0.035;
            let (from, to) = (hoop - 0.05, hoop + 0.05);
            ring((from - 0.012, RADIUS), (from, RADIUS + HEIGHT), BLUE.darkened(0.12));
            ring((from, RADIUS + HEIGHT), (to, RADIUS + HEIGHT), BLUE.lightened(0.05));
            ring((to, RADIUS + HEIGHT), (to + 0.012, RADIUS), BLUE.darkened(0.12));
        }
        // Where its plates are welded together.
        for seam in [2.15, 3.80, 5.70, 6.50] {
            ring((seam - 0.008, RADIUS + 0.004), (seam + 0.008, RADIUS + 0.004), BLUE.darkened(0.10));
        }
    }
}

/// Upright on the tank at a height, as seen from beside: X to the right, Z away from the tank.
fn on_tank(side: f32, x: f32, height: f32, out: f32) -> Affine3A {
    let turn = ((height - CENTRE - SLOPE * x.abs()) / RADIUS).asin();
    moved(side_wall(side, 0.0), x, height, 0.0)
        * Affine3A::from_translation(vec3(0.0, out * turn.sin(), (RADIUS + out) * turn.cos()))
        * Affine3A::from_rotation_x(-turn)
}

fn add_frame(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        b.block_at(moved(wall, 0.0, 1.09, -0.05), vec3(2.0 * HALF_FRAME, 0.21, 0.10), BLACK);
        for end in [-1.0, 1.0] {
            // The foot that carries the tank over the bogie.
            let foot = [vec2(4.55, FRAME_TOP), vec2(7.42, FRAME_TOP), vec2(6.95, 1.62), vec2(4.80, 1.62)];
            b.slab_at(side_wall(side, 1.06), &foot.map(|c| c * vec2(end, 1.0)), -0.05, 0.05, BLUE, true);
            let arch = [vec2(5.05, FRAME_TOP), vec2(6.75, FRAME_TOP), vec2(6.45, 1.34), vec2(5.35, 1.34)];
            b.slab_at(side_wall(side, 1.06), &arch.map(|c| c * vec2(end, 1.0)), 0.0, 0.056, CAST, false);
            // Feet of the hoops.
            for hoop in [2.88, 4.73] {
                b.block(at(side * 1.0, 1.42, end * hoop), vec3(0.16, 0.44, 0.20), BLUE.darkened(0.05));
            }
            add_hook(b, wall, end * 6.45, 1.02);
        }
        for along in [-0.65, 2.75] {
            let place = |x: f32, y: f32, out: f32| wall.transform_point3(vec3(along + x, y, out));
            b.bar(place(-0.28, 1.06, 0.07), place(0.28, 1.06, 0.07), 0.03, YELLOW);
            for x in [-0.28, 0.28] {
                b.bar(place(x, 1.16, 0.0), place(x, 1.05, 0.07), 0.03, YELLOW);
            }
        }
        // Valves on both sides, in a guard under the frame.
        let guard = [(-0.30, 0.98), (-0.05, 0.52), (0.85, 0.52), (1.12, 0.98)];
        for ends in guard.windows(2) {
            let [from, to] = [ends[0], ends[1]].map(|(x, y)| wall.transform_point3(vec3(x, y, -0.06)));
            b.bar(from, to, 0.08, BLACK);
        }
        let valve = |height: f32, out: f32| wall.transform_point3(vec3(0.40, height, out));
        b.cylinder(valve(0.80, -0.75), valve(0.72, -0.05), 0.09, 12, CAST);
        b.tipped_cylinder(valve(0.72, -0.05), valve(0.71, 0.02), 0.115, 14, CAST, GREY, false);
        b.bar(
            wall.transform_point3(vec3(-1.2, 0.86, -0.08)),
            wall.transform_point3(vec3(3.6, 0.86, -0.08)),
            0.04,
            CAST,
        );
    }
    b.block(at(0.0, 1.05, 0.0), vec3(0.5, 0.26, 2.0 * HALF_FRAME - 0.2), BLACK);
    for along in [-5.68, -4.2, -2.88, 0.0, 2.88, 4.2, 5.68] {
        b.block(at(0.0, 1.08, along), vec3(2.0 * HALF_WIDTH - 0.2, 0.18, 0.14), BLACK);
    }
    // Air for the brake, and its cylinder and rods.
    b.cylinder(at(0.72, 0.72, -3.9), at(0.72, 0.72, -2.75), 0.20, 16, CAST);
    b.cylinder(at(-0.72, 0.72, 2.75), at(-0.72, 0.72, 3.9), 0.20, 16, CAST);
    b.block(at(0.0, 0.78, -1.85), vec3(1.9, 0.24, 1.25), CAST);
    for end in [-1.0, 1.0] {
        b.bar(at(0.1, 0.74, end * 1.2), at(0.05, 0.60, end * 4.4), 0.045, GREY.darkened(0.3));
        add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, BLACK);
    }
}

/// Steps lead from a platform at the rear end to a walkway on top.
fn add_walkway(b: &mut ModelBuilder) {
    const TOP: f32 = 4.255;
    b.block(at(0.0, TOP, -2.45), vec3(0.56, 0.025, 8.7), GREY);
    b.block(at(0.0, TOP + 0.004, 0.55), vec3(1.10, 0.025, 2.9), GREY.darkened(0.08));
    for along in steps(-6.4, 1.3, 2.0) {
        for side in [-1.0, 1.0] {
            b.bar(at(side * 0.24, 4.10, along), at(side * 0.24, TOP, along), 0.03, GREY.darkened(0.2));
        }
    }
    b.tipped_cylinder(at(0.0, 4.10, 1.0), at(0.0, 4.283, 1.0), 0.26, 18, BLUE, BLUE.lightened(0.08), false);
    for side in [-1.0, 1.0] {
        let rail = [(1.35, -7.46), (3.10, -7.46), (3.80, -7.22), (4.24, -6.75)];
        for ends in rail.windows(2) {
            let [from, to] = [ends[0], ends[1]].map(|(height, along)| at(side * 0.25, height, along));
            b.bar(from, to, 0.04, BLUE);
        }
        // The railing around the platform, and yellow handles at the other end.
        let post = |height: f32, across: f32, along: f32| at(side * across, height, along);
        b.bar(post(1.20, 1.14, -7.50), post(2.28, 1.14, -7.50), 0.035, BLACK);
        b.bar(post(1.20, 0.62, -7.54), post(2.28, 0.62, -7.54), 0.035, BLACK);
        for height in [1.72, 2.28] {
            b.bar(post(height, 0.42, -7.54), post(height, 1.14, -7.52), 0.035, BLACK);
        }
        b.bar(post(1.24, 1.14, 7.50), post(2.24, 1.14, 7.50), 0.04, YELLOW);
        b.bar(post(2.24, 1.14, 7.50), post(2.24, 0.80, 7.50), 0.04, YELLOW);
        b.bar(post(1.24, 0.80, 7.50), post(2.24, 0.80, 7.50), 0.04, YELLOW);
    }
    for height in steps(1.55, 0.30, 3.2) {
        b.bar(at(-0.25, height, -7.46), at(0.25, height, -7.46), 0.03, BLUE);
    }
    for (height, along) in [(3.35, -7.37), (3.62, -7.28), (3.92, -7.09)] {
        b.bar(at(-0.25, height, along), at(0.25, height, along), 0.03, BLUE);
    }
    b.block(at(0.0, 1.225, -7.42), vec3(2.36, 0.03, 0.30), GREY.darkened(0.15));
    // The hand brake.
    b.bar(at(-0.86, 1.20, -7.44), at(-0.86, 2.40, -7.44), 0.05, GREY);
    b.bar(at(-0.98, 2.40, -7.44), at(-0.74, 2.40, -7.44), 0.05, BLACK);
}

fn add_signs(b: &mut ModelBuilder, side: f32) {
    let outward = |place: Affine3A| place.transform_vector3(Vec3::Z);
    // Diamonds that say what is dangerous about it.
    for (x, color) in [(-4.05, Color::srgb(0.70, 0.16, 0.12)), (-3.66, WHITE)] {
        let place = on_tank(side, x, 1.78, 0.014);
        let corners = [vec2(0.0, -0.16), vec2(0.16, 0.0), vec2(0.0, 0.16), vec2(-0.16, 0.0)];
        b.face(corners.map(|c| place.transform_point3(c.extend(0.0))), outward(place), color);
    }
    // A white mark in two halves, each pointed at its far end. It follows the tank.
    let mark = |b: &mut ModelBuilder, grown: f32, out: f32, color: Color| {
        for (near, far) in [(2.49, 1.98), (2.52, 3.03)] {
            let way = f32::signum(far - near);
            let rows = [near - grown * way * 0.4, (near + far) / 2.0, far - way * 0.13 + grown * way * 0.4];
            let half = 0.125 + grown;
            let point = |x: f32, y: f32| on_tank(side, 0.27 + x, y, out).transform_point3(Vec3::ZERO);
            for ends in rows.windows(2) {
                let corners =
                    [point(-half, ends[0]), point(half, ends[0]), point(half, ends[1]), point(-half, ends[1])];
                b.face(corners, outward(on_tank(side, 0.27, ends[0], out)), color);
            }
            let tip = far + way * grown;
            let corners = [point(-half, rows[2]), point(half, rows[2]), point(0.0, tip), point(0.0, tip)];
            b.face(corners, outward(on_tank(side, 0.27, far, out)), color);
        }
    };
    mark(b, 0.02, 0.012, BLACK);
    mark(b, 0.0, 0.016, WHITE);
    let wall = side_wall(side, HALF_WIDTH);
    let board = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, color: Color| {
        b.slab_at(wall, &rounded_rect(0.01, vec2(x, y), vec2(width, height)), 0.0, 0.02, color, false);
    };
    board(b, -5.68, 1.05, 0.30, 0.26, WHITE);
    board(b, -4.58, 1.05, 0.40, 0.30, Color::srgb(0.90, 0.36, 0.08));

    const NARROW: Style = Style::narrow(0.88);
    let write = |b: &mut ModelBuilder, place: Affine3A, text: &str, height: f32, color: Color| {
        b.write(place, text, height, color, NARROW.left())
    };
    // It crosses a hoop, so it stands out as far as that.
    cargo_logo(b, on_tank(side, 4.33, 2.72, 0.045), 0.86, DARK_BLUE, WHITE);
    write(b, on_tank(side, 4.86, 2.72, 0.045), "Cargo", 0.50, WHITE);
    for (text, x, y, height) in [
        ("31  54  7839 021-8", -6.30, 1.90, 0.12),
        ("RIV  CZ-ČDC  Zacns", -6.30, 1.76, 0.12),
        ("98 m³", -6.30, 2.04, 0.10),
        ("22 500 kg", -5.50, 2.04, 0.10),
        ("L4BH", 4.95, 1.76, 0.12),
        ("Nejvyšší tlak 3 bar", 4.95, 1.90, 0.09),
    ] {
        write(b, on_tank(side, x, y, 0.016), text, height, WHITE);
    }
    b.write(moved(wall, -4.58, 1.05, 0.024), "30\n1202", 0.12, BLACK, NARROW);
    for (text, x) in [("|← 11,36 m →|", -3.6), ("16,40 m", 4.2)] {
        write(b, moved(wall, x, 1.10, 0.005), text, 0.08, WHITE);
    }
    for end in [-1.0, 1.0] {
        b.write(moved(end_wall(end, HALF_FRAME), 0.0, 1.17, 0.004), "7839 021-8", 0.08, WHITE, NARROW);
    }
}
