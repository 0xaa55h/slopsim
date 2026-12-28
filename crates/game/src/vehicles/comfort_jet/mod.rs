//! Open second class coach Bmpz885 of České dráhy, a middle coach of the ComfortJet built by Siemens and
//! Škoda. Heights are above the rail top. From the maker's data sheet (class Bmpz1): 26.5 m over couplings,
//! body 25.98 m, 2.825 m wide, 4.05 m high, pivots 19 m and bogie axles 2.5 m apart, wheels of 0.92 m. The
//! rest is measured on a photograph of 73 54 20-90 307-3, straightened by its four axles and its roof.

mod control_car;

use super::VehicleModel;
use crate::lettering::{Picture, Style};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Vec2, Vec3, vec2, vec3};
use sim::math::floor_to_int;
use std::f32::consts::{FRAC_PI_2, PI};
use std::ops::Range;
use std::sync::LazyLock;

const LENGTH: f32 = 26.5;
const AXLE_SPACING: f32 = 2.5;
const WHEEL_RADIUS: f32 = 0.46;
const WHEEL_CENTRE: f32 = 0.75;
const HALF_LENGTH: f32 = 12.99;
const HALF_WIDTH: f32 = 1.4125;
const WALL_BOTTOM: f32 = 0.98;
const WHITE_TOP: f32 = 1.76;
const STRIPE_TOP: f32 = 1.91;
const BLUE_TOP: f32 = 3.25;
const EAVE: f32 = 3.40;
const EAVE_WIDTH: f32 = 1.385;
const ROOF_TOP: f32 = 4.05;
const WINDOW_PITCH: f32 = 1.9;
const DOOR: f32 = 12.05;
const DOOR_HALF: f32 = 0.56;
const SKIRT_BOTTOM: f32 = 0.38;
const DARK: Color = Color::srgb_u8(0x23, 0x2a, 0x58);
/// Sampled from the photograph: brighter than the dark blue of the older coaches.
const DOOR_BLUE: Color = Color::srgb_u8(0x1a, 0x3a, 0x7e);
const LIGHT: Color = Color::srgb_u8(0x15, 0x86, 0xe2);
const WHITE: Color = Color::srgb(0.88, 0.89, 0.88);
const BLACK: Color = Color::srgb(0.08, 0.08, 0.09);
const RUBBER: Color = Color::srgb(0.11, 0.11, 0.12);
const UNDERFRAME: Color = Color::srgb(0.19, 0.19, 0.20);
const STEEL: Color = Color::srgb(0.42, 0.42, 0.43);
const BRIGHT: Color = Color::srgb(0.70, 0.71, 0.72);
const GLASS: Color = Color::srgb(0.14, 0.17, 0.19);
const EDGE: Color = Color::srgb(0.30, 0.31, 0.32);
const RED: Color = Color::srgb(0.85, 0.12, 0.10);
const GREEN: Color = Color::srgb(0.05, 0.55, 0.35);
const NARROW: Style = Style::narrow(0.88);
const AMBER: Color = Color::srgb(0.95, 0.75, 0.25);
/// The skirts curve in under the coach, as (half width, height).
const SKIRT: [Vec2; 5] =
    [vec2(HALF_WIDTH, 0.96), vec2(1.40, 0.82), vec2(1.35, 0.66), vec2(1.26, 0.51), vec2(1.13, SKIRT_BOTTOM)];

pub(super) use control_car::{BENDS as CAB_BENDS, cab_at};

static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));

pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: None }
}

/// The one with a cab at its front.
pub fn build_control_car() -> VehicleModel {
    VehicleModel { body: ModelBuilder::make(control_car::build_body), bogie: &BOGIE, pantograph: None, load: None }
}

/// A place on the roof, by the angle up from the eave.
fn on_roof(angle: f32, proud: f32) -> Vec2 {
    // Flatter on top than a circle.
    vec2(
        f32::powf(f32::max(0.0, f32::cos(angle)), 0.8) * (EAVE_WIDTH + proud),
        EAVE + f32::sin(angle) * (ROOF_TOP - EAVE + proud),
    )
}

fn build_body(b: &mut ModelBuilder) {
    add_shell(b, HALF_LENGTH, HALF_LENGTH);
    for side in [-1.0, 1.0] {
        add_side(b, side);
    }
    for end in [-1.0, 1.0] {
        add_end(b, end, LENGTH / 2.0 - HALF_LENGTH);
        b.block(at(0.0, 0.76, end * 12.15), vec3(2.5, 0.40, 1.55), UNDERFRAME);
    }
    b.block(at(0.0, WALL_BOTTOM - 0.02, 0.0), vec3(2.76, 0.06, 2.0 * HALF_LENGTH - 0.2), UNDERFRAME);
}

/// The walls and the roof, each up to a place ahead of the middle. Behind they are always as long.
fn add_shell(b: &mut ModelBuilder, wall_front: f32, roof_front: f32) {
    const PIECES: usize = 10;
    const COLORS: [Color; 4] = [WHITE, DOOR_BLUE, LIGHT, WHITE];
    let mut outline = [WALL_BOTTOM, WHITE_TOP, STRIPE_TOP, BLUE_TOP].map(|height| vec2(HALF_WIDTH, height)).to_vec();
    outline.extend((0..=PIECES).map(|i| on_roof(FRAC_PI_2 * i as f32 / PIECES as f32, 0.0)));
    for i in 0..outline.len() - 1 {
        let (low, high) = (outline[i], outline[i + 1]);
        let color = COLORS.get(i).copied().unwrap_or(DOOR_BLUE);
        let front = if i < COLORS.len() { wall_front } else { roof_front };
        for side in [-1.0, 1.0] {
            b.face(
                [
                    at(side * low.x, low.y, -HALF_LENGTH),
                    at(side * low.x, low.y, front),
                    at(side * high.x, high.y, front),
                    at(side * high.x, high.y, -HALF_LENGTH),
                ],
                at(side * (high.y - low.y + 0.001), low.x - high.x, 0.0),
                color,
            );
            let ends: &[f32] = if roof_front < HALF_LENGTH { &[-1.0] } else { &[-1.0, 1.0] };
            for end in ends {
                b.face(
                    [
                        at(0.0, low.y, end * HALF_LENGTH),
                        at(side * low.x, low.y, end * HALF_LENGTH),
                        at(side * high.x, high.y, end * HALF_LENGTH),
                        at(0.0, high.y, end * HALF_LENGTH),
                    ],
                    at(0.0, 0.0, *end),
                    BLACK,
                );
            }
        }
    }
    // Ribs along the roof.
    for side in [-1.0, 1.0] {
        for angle in [0.25, 0.40, 0.56, 0.74, 0.95, 1.2] {
            let place = on_roof(angle, 0.0);
            b.bar(
                at(side * place.x, place.y, -HALF_LENGTH + 0.03),
                at(side * place.x, place.y, roof_front - 0.03),
                0.03,
                DOOR_BLUE.lightened(0.10),
            );
        }
    }
}

/// Something flat on a side: its middle, its size and how far it stands out.
fn patch(
    b: &mut ModelBuilder,
    side: f32,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    radius: f32,
    proud: f32,
    color: Color,
) {
    let outline = rounded_rect(radius, vec2(x, y), vec2(width, height));
    b.slab_at(side_wall(side, HALF_WIDTH), &outline, 0.0, proud, color, true);
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let windows: [(f32, f32); 10] = std::array::from_fn(|i| ((i as f32 - 4.5) * WINDOW_PITCH, 1.48));
    add_windows(b, side, (0.0, 18.75), &windows);
    for end in [-1.0, 1.0] {
        add_door_end(b, side, end);
    }
    // Destination display on the left, brake indicator boxes on both sides.
    patch(b, side, (-10.18, 2.48), (0.68, 0.41), 0.02, 0.014, EDGE);
    patch(b, side, (-10.18, 2.48), (0.60, 0.33), 0.01, 0.020, BLACK);
    for (row, width) in [0.50, 0.40, 0.46, 0.36].into_iter().enumerate() {
        let sideways = if row % 2 == 0 { 0.0 } else { (row as f32 - 2.0) * 0.05 };
        patch(b, side, (-10.18 + sideways, 2.59 - row as f32 * 0.072), (width, 0.034), 0.004, 0.023, AMBER);
    }
    patch(b, side, (-10.36, 1.30), (0.31, 0.19), 0.01, 0.012, RED);
    patch(b, side, (-10.36, 1.30), (0.20, 0.09), 0.01, 0.020, RED.darkened(0.35));
    patch(b, side, (10.85, 1.55), (0.24, 0.26), 0.01, 0.012, BLACK);
    patch(b, side, (10.85, 1.25), (0.26, 0.18), 0.01, 0.012, RED);
    patch(b, side, (-10.37, 3.07), (0.19, 0.22), 0.02, 0.008, LIGHT.darkened(0.12));
    add_skirt(b, side, (-7.62, 7.62));
    for spot in [-6.55, -4.95, -3.12, -1.55, 0.32, 2.20, 3.45, 5.10] {
        add_joint(b, side, spot);
    }
    // An open recess, and grilles.
    on_skirt(b, side, (-3.95, -3.35), 1..3, BLACK, 0.004);
    for spot in [-1.05, -0.42] {
        add_grille(b, side, spot);
    }
}

/// Windows in one dark band: the middle and the width of each and of the band.
fn add_windows(b: &mut ModelBuilder, side: f32, band: (f32, f32), windows: &[(f32, f32)]) {
    let middle = 2.47;
    let tall = 0.86;
    patch(b, side, (band.0, middle), (band.1, tall + 0.03), 0.09, 0.006, BLACK);
    for &(spot, width) in windows {
        patch(b, side, (spot, middle), (width, tall), 0.09, 0.010, EDGE);
        patch(b, side, (spot, middle), (width - 0.04, tall - 0.04), 0.075, 0.014, GLASS);
    }
}

fn add_door(b: &mut ModelBuilder, side: f32, door: f32) {
    let bottom = 0.78;
    let top = 3.19;
    patch(b, side, (door, (bottom + top) / 2.0), (2.0 * DOOR_HALF + 0.07, top - bottom + 0.05), 0.03, 0.008, BLACK);
    patch(b, side, (door, (bottom + top) / 2.0), (2.0 * DOOR_HALF, top - bottom), 0.02, 0.018, DOOR_BLUE);
    patch(b, side, (door, 2.155), (0.42, 1.44), 0.20, 0.024, EDGE);
    patch(b, side, (door, 2.155), (0.385, 1.405), 0.185, 0.028, BLACK);
    // Gutter over the door.
    patch(b, side, (door, 3.225), (1.30, 0.02), 0.005, 0.04, BLACK);
    // The class in a frame, three rows of signs below it.
    patch(b, side, (door, 2.66), (0.25, 0.24), 0.01, 0.031, Color::WHITE);
    patch(b, side, (door, 2.66), (0.22, 0.21), 0.008, 0.034, BLACK);
    for half in [-1.0, 1.0] {
        for spot in [2.455, 2.21] {
            patch(b, side, (door + half * 0.067, spot), (0.108, 0.108), 0.008, 0.031, Color::WHITE);
            patch(b, side, (door + half * 0.067, spot), (0.088, 0.088), 0.006, 0.034, BLACK);
            patch(b, side, (door + half * 0.067, spot), (0.045, 0.055), 0.012, 0.037, Color::WHITE);
        }
    }
    patch(b, side, (door, 2.332), (0.24, 0.10), 0.008, 0.031, Color::WHITE);
    patch(b, side, (door, 2.332), (0.22, 0.08), 0.006, 0.034, BLACK);
    // Lock, buttons and the socket beside the door.
    patch(b, side, (door + 0.38, 1.67), (0.05, 0.05), 0.02, 0.03, BRIGHT);
}

/// The last door of a side with what is around it, at the right (1) or the left end (-1).
fn add_door_end(b: &mut ModelBuilder, side: f32, end: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    let door = end * DOOR;
    // Under the door the body goes lower, down to a step that folds out.
    let corner = |along: f32, height: f32, inset: f32| wall.transform_point3(vec3(end * along, height, -inset));
    b.face(
        [
            corner(11.10, 0.73, 0.0),
            corner(HALF_LENGTH, 0.73, 0.0),
            corner(HALF_LENGTH, WALL_BOTTOM, 0.0),
            corner(11.0, WALL_BOTTOM, 0.0),
        ],
        Vec3::from(wall.z_axis),
        WHITE,
    );
    b.face(
        [
            corner(11.28, 0.53, 0.07),
            corner(HALF_LENGTH, 0.53, 0.07),
            corner(HALF_LENGTH, 0.72, 0.0),
            corner(11.10, 0.72, 0.0),
        ],
        Vec3::from(wall.z_axis),
        WHITE,
    );
    b.face(
        [corner(11.10, 0.73, 0.0), corner(11.28, 0.53, 0.07), corner(11.28, 0.53, 0.6), corner(11.0, WALL_BOTTOM, 0.6)],
        Vec3::from(wall.x_axis) * -end,
        UNDERFRAME,
    );
    add_door(b, side, door);
    let beside = end * 12.80;
    patch(b, side, (beside, 1.44), (0.13, 0.34), 0.02, 0.008, WHITE.darkened(0.12));
    b.cylinder(
        wall.transform_point3(vec3(beside, 1.54, 0.0)),
        wall.transform_point3(vec3(beside, 1.54, 0.022)),
        0.045,
        14,
        GREEN,
    );
    b.cylinder(
        wall.transform_point3(vec3(beside, 1.42, 0.0)),
        wall.transform_point3(vec3(beside, 1.42, 0.022)),
        0.045,
        14,
        BRIGHT,
    );
    patch(b, side, (beside, 1.12), (0.14, 0.22), 0.02, 0.03, BLACK);
    patch(b, side, (beside, 1.14), (0.09, 0.14), 0.02, 0.05, WHITE);
    // Beside each bogie the wall hangs down in a lobe, where the damper is fixed.
    let lobe = if end < 0.0 { -8.83 } else { 9.43 };
    const PIECES: usize = 12;
    let share = |i: usize| i as f32 / PIECES as f32;
    let edge = |i: usize| {
        let depth = WALL_BOTTOM - 0.21 * (PI * share(i)).sin().max(0.0).powf(0.7);
        [depth, WALL_BOTTOM + 0.01].map(|up| wall.transform_point3(vec3(lobe - 0.72 + 1.44 * share(i), up, 0.0)))
    };
    for i in 0..PIECES {
        let ([low, high], [next_low, next_high]) = (edge(i), edge(i + 1));
        b.face([low, next_low, next_high, high], Vec3::from(wall.z_axis), WHITE);
    }
    patch(b, side, (end * 9.27, 1.08), (0.14, 0.14), 0.065, 0.012, STEEL);
}

/// Paints a part of the skirt between two places along a side, and between two of its bends.
fn on_skirt(b: &mut ModelBuilder, side: f32, (from, to): (f32, f32), rows: Range<usize>, color: Color, proud: f32) {
    for i in rows {
        let (high, low) = (SKIRT[i], SKIRT[i + 1]);
        let outward = at(side * (high.y - low.y), low.x - high.x, 0.0);
        let lift = outward.normalize() * proud;
        let point = |p: Vec2, along: f32| at(side * p.x, p.y, side * along) + lift;
        b.face([point(low, from), point(low, to), point(high, to), point(high, from)], outward, color);
    }
}

/// Between two lids.
fn add_joint(b: &mut ModelBuilder, side: f32, spot: f32) {
    on_skirt(b, side, (spot - 0.007, spot + 0.007), 0..SKIRT.len() - 1, WHITE.darkened(0.4), 0.003);
}

fn add_grille(b: &mut ModelBuilder, side: f32, spot: f32) {
    on_skirt(b, side, (spot - 0.27, spot + 0.27), 1..3, BLACK, 0.004);
    for slat in 0..6 {
        let from = spot - 0.24 + slat as f32 * 0.09;
        on_skirt(b, side, (from, from + 0.02), 1..3, STEEL, 0.008);
    }
}

/// Skirts over the equipment from one place along a side to another, cut back towards the bogies.
fn add_skirt(b: &mut ModelBuilder, side: f32, (from, to): (f32, f32)) {
    const LAST: usize = SKIRT.len() - 1;
    let cut = |i: usize| 0.42 * (i as f32 / LAST as f32).powf(1.5);
    // Its ends as someone sees them who looks along the coach.
    let ends = if side > 0.0 { (from, to) } else { (-to, -from) };
    let reach = |i: usize| [ends.0 + cut(i), ends.1 - cut(i)];
    for i in 0..LAST {
        let (high, low) = (SKIRT[i], SKIRT[i + 1]);
        let ([low_rear, low_front], [high_rear, high_front]) = (reach(i + 1), reach(i));
        b.face(
            [
                at(side * low.x, low.y, low_rear),
                at(side * low.x, low.y, low_front),
                at(side * high.x, high.y, high_front),
                at(side * high.x, high.y, high_rear),
            ],
            at(side * (high.y - low.y), low.x - high.x, 0.0),
            WHITE,
        );
        for (way, low_end, high_end) in [(-1.0, low_rear, high_rear), (1.0, low_front, high_front)] {
            b.face(
                [
                    at(0.0, low.y, low_end),
                    at(side * low.x, low.y, low_end),
                    at(side * high.x, high.y, high_end),
                    at(0.0, high.y, high_end),
                ],
                at(0.0, 0.0, way),
                UNDERFRAME,
            );
        }
    }
    let [rear, front] = reach(LAST);
    b.face(
        [
            at(0.0, SKIRT_BOTTOM, rear),
            at(side * SKIRT[LAST].x, SKIRT_BOTTOM, rear),
            at(side * SKIRT[LAST].x, SKIRT_BOTTOM, front),
            at(0.0, SKIRT_BOTTOM, front),
        ],
        Vec3::NEG_Y,
        UNDERFRAME,
    );
    // Joint under the wall.
    let joint = rounded_rect(0.003, vec2((from + to) / 2.0, 0.97), vec2(to - from, 0.014));
    b.slab_at(side_wall(side, HALF_WIDTH), &joint, 0.0, 0.004, WHITE.darkened(0.55), true);
}

/// An end with a passage, whose bellows and buffers reach so far beyond the body.
fn add_end(b: &mut ModelBuilder, end: f32, reach: f32) {
    let wall = end_wall(end, HALF_LENGTH);
    // A bellows of the size of the coach closes the gap to the next one; its folds are narrower than its frame.
    let ring = |b: &mut ModelBuilder, inset: f32, from: f32, to: f32| {
        let mut outline = vec![vec2(HALF_WIDTH - inset, 1.28), vec2(HALF_WIDTH - inset, BLUE_TOP)];
        outline.extend((1..=7).map(|i| on_roof(1.45 * i as f32 / 7.0, -inset)));
        let other_half: Vec<_> = outline.iter().rev().map(|p| vec2(-p.x, p.y)).collect();
        outline.extend(other_half);
        b.slab_at(wall, &outline, from, to, RUBBER, true);
    };
    ring(b, 0.03, 0.0, 0.05);
    for fold in 0..floor_to_int((reach - 0.05) / 0.062) {
        ring(b, 0.14, 0.05 + fold as f32 * 0.062, 0.075 + fold as f32 * 0.062);
        ring(b, 0.08, 0.075 + fold as f32 * 0.062, 0.112 + fold as f32 * 0.062);
    }
    // The passage, seen where no coach follows.
    let patch = |b: &mut ModelBuilder,
                 x: f32,
                 y: f32,
                 width: f32,
                 height: f32,
                 radius: f32,
                 from: f32,
                 to: f32,
                 color: Color| {
        b.slab_at(wall, &rounded_rect(radius, vec2(x, y), vec2(width, height)), from, to, color, true)
    };
    patch(b, 0.0, 2.28, 1.36, 2.06, 0.08, 0.2, reach - 0.012, RUBBER.lightened(0.06));
    patch(b, 0.0, 2.27, 1.10, 1.98, 0.04, 0.2, reach - 0.006, EDGE);
    for half in [-1.0, 1.0] {
        patch(b, half * 0.26, 2.45, 0.30, 1.20, 0.05, 0.2, reach - 0.002, GLASS);
    }
    // Headstock, coupling and hoses under it.
    b.block_at(moved(wall, 0.0, 1.05, -0.115), vec3(2.6, 0.36, 0.25), UNDERFRAME);
    b.cylinder(
        wall.transform_point3(vec3(0.0, 0.98, -0.1)),
        wall.transform_point3(vec3(0.0, 0.98, 0.20)),
        0.11,
        12,
        STEEL,
    );
    b.block_at(moved(wall, 0.0, 0.98, 0.20), vec3(0.34, 0.24, 0.08), STEEL);
    for side in [-1.0, 1.0] {
        let across = 0.875;
        let height = 1.06;
        b.cylinder(
            wall.transform_point3(vec3(side * across, height, 0.0)),
            wall.transform_point3(vec3(side * across, height, reach - 0.06)),
            0.10,
            12,
            STEEL,
        );
        b.slab_at(
            wall,
            &rounded_rect(0.06, vec2(side * across, height), vec2(0.55, 0.32)),
            reach - 0.06,
            reach,
            BLACK,
            true,
        );
        for (along, low) in [(0.45, 0.56), (0.62, 0.48)] {
            b.bar(
                wall.transform_point3(vec3(side * along, 0.95, 0.0)),
                wall.transform_point3(vec3(side * along, low, 0.14)),
                0.045,
                RUBBER,
            );
            b.bar(
                wall.transform_point3(vec3(side * along, low, 0.14)),
                wall.transform_point3(vec3(side * (along - 0.12), low - 0.03, 0.22)),
                0.045,
                RUBBER,
            );
        }
    }
}

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        // The frame hangs low between the wheels and carries an air spring.
        for end in [-1.0, 1.0] {
            b.block(at(side * 1.02, 0.76, end * 1.12), vec3(0.18, 0.14, 1.25), UNDERFRAME);
            b.bar(at(side * 1.04, 0.74, end * 0.58), at(side * 1.04, 0.42, end * 0.36), 0.15, UNDERFRAME);
        }
        b.block(at(side * 1.05, 0.40, 0.0), vec3(0.22, 0.12, 0.90), UNDERFRAME);
        b.cylinder(at(side * 1.02, 0.62, 0.0), at(side * 1.02, 0.70, 0.0), 0.27, 18, RUBBER);
        b.cylinder(at(side * 1.02, 0.70, 0.0), at(side * 1.02, 0.84, 0.0), 0.31, 18, RUBBER.lightened(0.05));
        b.cylinder(at(side * 1.02, 0.84, 0.0), at(side * 1.02, 0.94, 0.0), 0.26, 18, UNDERFRAME);
        // Damper against swaying, along the coach.
        b.cylinder(at(side * 1.27, 0.46, -0.42), at(side * 1.27, 0.58, 0.25), 0.055, 10, UNDERFRAME.lightened(0.05));
        b.cylinder(at(side * 1.27, 0.58, 0.25), at(side * 1.27, 0.64, 0.62), 0.032, 8, BRIGHT);
        b.block(at(side * 1.22, 0.70, 0.68), vec3(0.18, 0.26, 0.12), WHITE);
        for axle in [-1.0, 1.0] {
            let spot = axle * AXLE_SPACING / 2.0;
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.07), WHEEL_RADIUS, spot),
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, spot),
                WHEEL_RADIUS,
                24,
                STEEL,
            );
            b.cylinder(
                at(side * WHEEL_CENTRE, WHEEL_RADIUS, spot),
                at(side * (WHEEL_CENTRE + 0.075), WHEEL_RADIUS, spot),
                WHEEL_RADIUS - 0.07,
                24,
                UNDERFRAME,
            );
            // Axle box with a spring on either side, and an upright damper.
            b.block(at(side * 1.06, 0.42, spot), vec3(0.24, 0.20, 0.66), UNDERFRAME);
            b.cylinder(
                at(side * 1.02, WHEEL_RADIUS, spot),
                at(side * 1.21, WHEEL_RADIUS, spot),
                0.13,
                14,
                UNDERFRAME.lightened(0.06),
            );
            for spring in [-0.27, 0.27] {
                b.cylinder(
                    at(side * 1.06, 0.22, spot + spring),
                    at(side * 1.06, 0.33, spot + spring),
                    0.06,
                    10,
                    UNDERFRAME,
                );
                for coil in [0.52, 0.61, 0.70] {
                    b.cylinder(
                        at(side * 1.06, coil, spot + spring),
                        at(side * 1.06, coil + 0.07, spot + spring),
                        0.115,
                        12,
                        RUBBER.lightened(0.06),
                    );
                }
            }
            b.cylinder(at(side * 1.24, 0.52, spot + 0.05), at(side * 1.24, 0.86, spot - 0.05), 0.035, 8, BRIGHT);
        }
    }
    for axle in [-1.0, 1.0] {
        let spot = axle * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, spot), at(WHEEL_CENTRE, WHEEL_RADIUS, spot), 0.08, 12, STEEL);
        // Three brake discs on each axle.
        for disc in [-0.38, 0.0, 0.38] {
            b.cylinder(at(disc - 0.05, WHEEL_RADIUS, spot), at(disc + 0.05, WHEEL_RADIUS, spot), 0.31, 16, STEEL);
        }
    }
    b.block(at(0.0, 0.70, 0.0), vec3(1.9, 0.20, 0.5), UNDERFRAME);
}

fn add_text(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let on_wall = |x: f32, y: f32| moved(side_wall(side, HALF_WIDTH), x, y, 0.015);
        b.picture(on_wall(-7.92, 1.475), Picture::CeskeDrahy, 0.74, DARK);
        b.write(on_wall(-7.58, 1.47), "České dráhy", 0.27, LIGHT, NARROW.left());
        b.write(on_wall(-7.58, 1.26), "Národní dopravce", 0.115, DARK, NARROW.left());
        // Two colours in one word.
        b.write(on_wall(8.14, 1.44), "Comfort", 0.32, LIGHT, NARROW.right());
        b.write(on_wall(8.14, 1.44), "Jet", 0.36, DARK, NARROW.left());
        b.write(on_wall(-4.15, 1.07), "CZ-ČD  73 54 20-90 307-3  Bmpz⁸⁸⁵", 0.12, BLACK, NARROW.left());
        for end in [-1.0, 1.0] {
            write_on_door(b, side, end * DOOR, "2", "11–117");
        }
    }
}

/// The class and the numbers of the seats.
fn write_on_door(b: &mut ModelBuilder, side: f32, door: f32, class: &str, seats: &str) {
    let on_door = |y: f32| moved(side_wall(side, HALF_WIDTH), door, y, 0.038);
    b.write(on_door(2.66), class, 0.20, Color::WHITE, NARROW);
    b.write(on_door(2.332), seats, 0.065, Color::WHITE, NARROW);
}
