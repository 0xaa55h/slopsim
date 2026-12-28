//! Control car Afmpz of České dráhy, a first class coach with a cab at its front. From the maker's data sheet: 26.85 m
//! over buffers, pivots 19 m apart, 53.9 t. The shape is measured on the type drawing in the presentation of the
//! ComfortJet by České dráhy (2024), at 115.4 pixels for a metre; colours and the front on photographs of 80-90 010-0
//! and 019-1. Behind the cab it is the same as the other coaches.

use super::{
    BLACK, BLUE_TOP, BRIGHT, DARK, DOOR_BLUE, DOOR_HALF, EAVE, EAVE_WIDTH, EDGE, GLASS, HALF_LENGTH, HALF_WIDTH, LIGHT,
    NARROW, RED, ROOF_TOP, STEEL, UNDERFRAME, WALL_BOTTOM, WHITE, add_door, add_door_end, add_end, add_grille,
    add_joint, add_shell, add_skirt, add_windows, on_skirt, patch, write_on_door,
};
use crate::lettering::Picture;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::cab_shell::{CabShell, Level, edge_at, level};
use crate::vehicles::electric_parts::{YELLOW, add_buffer, add_coupling, add_hoses, add_plough};
use bevy::color::Color;
use glam::{Vec2, Vec3, vec2, vec3};
use sim::math::lerp;
use std::f32::consts::FRAC_PI_2;

/// Half the length over buffers.
const HALF: f32 = 13.425;
/// The buffers of the cab reach further from the middle of the pivots than the other end does.
const FRONT: f32 = 13.545;
const DOOR: f32 = 6.76;
/// The bands of the other coaches end here.
const BANDS_END: f32 = 7.38;
/// The ribbed roof ends here, and gets lower from here on.
const ROOF_END: f32 = 10.15;
/// The seam of the cab, from which on it gets narrower.
const SEAM: f32 = 11.90;
/// The black bumper begins here.
const BUMPER: f32 = 12.41;
const CAB_BOTTOM: f32 = 1.33;
/// Between the wall and the roof of the cab.
const CAB_EAVE: f32 = 3.28;
const CAB_TOP: f32 = 3.881;
/// White above it, light blue below, in the middle of the front and beside it.
const MASK_TOP: f32 = 2.36;
const LID: f32 = 1.12;
const GLASS_BOTTOM: f32 = 2.49;
const GLASS_TOP: f32 = 3.45;
const CAB_BLACK: Color = Color::srgb(0.13, 0.14, 0.15);
const FIRST_CLASS: Color = Color::srgb(0.96, 0.72, 0.18);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const TAIL_UNLIT: Color = Color::srgb(0.38, 0.16, 0.15);
const BUMPER_GREY: Color = Color::srgb(0.20, 0.21, 0.22);

static SHELL: CabShell = CabShell { seam: SEAM, upright_to: 9.0, levels: &SHAPE };

/// Above the eave they are the roof at the seam, as `roof_at` gives it.
static SHAPE: [Level; 16] = [
    level(CAB_BOTTOM, HALF_WIDTH, 12.93, 1.33, LID),
    level(1.90, HALF_WIDTH, 13.00, 1.33, LID),
    level(2.28, HALF_WIDTH, 13.05, 1.33, LID),
    level(2.39, HALF_WIDTH, 13.09, 1.33, LID),
    level(2.55, HALF_WIDTH, 13.02, 1.33, LID),
    level(2.90, HALF_WIDTH, 12.86, 1.32, LID),
    level(3.10, HALF_WIDTH, 12.77, 1.31, LID),
    level(CAB_EAVE, HALF_WIDTH, 12.68, 1.30, LID),
    level(3.374, 1.3987, 12.63, 1.28, 1.11),
    level(3.4657, 1.3570, 12.56, 1.24, 1.09),
    level(3.5528, 1.2882, 12.475, 1.18, 1.04),
    level(3.6333, 1.1923, 12.395, 1.09, 0.96),
    level(3.7050, 1.0705, 12.31, 0.98, 0.86),
    level(3.7662, 0.9231, 12.21, 0.85, 0.74),
    level(3.8155, 0.7503, 12.10, 0.70, 0.60),
    level(3.8516, 0.5517, 11.985, 0.52, 0.44),
];

/// Where the shell of the cab bends below its roof.
pub const BENDS: [f32; 5] = [2.28, 2.39, 2.55, 2.90, 3.10];

/// Half width and half length of the cab at a height.
pub fn cab_at(height: f32) -> (f32, f32) {
    let level = SHELL.level_at(height);
    (level.width, level.length)
}

// Edges of the colours, as (metres ahead of the middle, height).
/// Of the black around the side window, which has a wing behind it.
const BLACK_BOTTOM: [Vec2; 14] = [
    vec2(9.20, 3.20),
    vec2(9.60, 3.10),
    vec2(10.00, 2.94),
    vec2(10.25, 2.78),
    vec2(10.40, 2.62),
    vec2(10.44, 2.98),
    vec2(10.50, 3.15),
    vec2(10.62, 3.15),
    vec2(10.74, 2.88),
    vec2(10.88, 2.56),
    vec2(11.00, 2.42),
    vec2(11.16, 2.36),
    vec2(11.45, 2.33),
    vec2(SEAM, 2.33),
];
/// Of the white band under the roof.
const WHITE_LOW: [Vec2; 4] = [vec2(BANDS_END, BLUE_TOP), vec2(9.20, 3.20), vec2(9.60, 3.17), vec2(10.0, 3.15)];
/// Of the dark blue wave, above and below, and of the dark blue under the white field.
const WAVE_TOP: [Vec2; 9] = [
    vec2(BANDS_END, 1.91),
    vec2(8.58, 1.90),
    vec2(9.10, 1.88),
    vec2(9.50, 1.83),
    vec2(10.10, 1.69),
    vec2(10.68, 1.51),
    vec2(11.20, 1.40),
    vec2(11.60, 1.35),
    vec2(SEAM, CAB_BOTTOM),
];
const FIELD_TOP: [Vec2; 9] = [
    vec2(BANDS_END, 1.76),
    vec2(8.60, 1.75),
    vec2(9.10, 1.71),
    vec2(9.50, 1.65),
    vec2(9.90, 1.57),
    vec2(10.20, 1.48),
    vec2(10.40, 1.39),
    vec2(10.48, 1.31),
    vec2(SEAM, 1.31),
];
const FIELD_BOTTOM: [Vec2; 7] = [
    vec2(BANDS_END, 1.05),
    vec2(8.40, 1.05),
    vec2(9.30, 1.13),
    vec2(9.90, 1.18),
    vec2(10.30, 1.24),
    vec2(10.48, 1.31),
    vec2(SEAM, 1.31),
];
/// Of the white around the front: from the black and light blue, and from the dark blue around the windscreen. These
/// run from the top down.
const WHITE_REAR: [Vec2; 7] = [
    vec2(SEAM, 3.14),
    vec2(12.12, 2.92),
    vec2(12.25, 2.66),
    vec2(12.36, MASK_TOP),
    vec2(12.47, 2.23),
    vec2(12.62, 2.12),
    vec2(12.80, 2.07),
];
const WHITE_FRONT: [Vec2; 7] = [
    vec2(11.99, CAB_EAVE),
    vec2(12.16, 3.22),
    vec2(12.33, 3.06),
    vec2(12.50, 2.82),
    vec2(12.68, 2.54),
    vec2(12.76, 2.43),
    vec2(12.90, MASK_TOP),
];

/// Reads an edge at a place along the car.
fn height_at(edge: &[Vec2], along: f32) -> f32 {
    let next = edge.iter().position(|p| p.x >= along).unwrap_or(edge.len() - 1);
    if next == 0 || along >= edge[next].x {
        return edge[next].y;
    }
    let (from, to) = (edge[next - 1], edge[next]);
    lerp(from.y, to.y, (along - from.x) / (to.x - from.x))
}

pub fn build_body(b: &mut ModelBuilder) {
    add_shell(b, BANDS_END, ROOF_END);
    for side in [-1.0, 1.0] {
        add_wall(b, side);
        add_side(b, side);
        add_cab(b, side);
        add_front(b, side);
        add_text(b, side);
    }
    add_middle_of_front(b);
    add_roof(b);
    add_end(b, -1.0, HALF - HALF_LENGTH);
    b.block(at(0.0, 0.76, -12.15), vec3(2.5, 0.40, 1.55), UNDERFRAME);
    let floor = BUMPER + HALF_LENGTH - 0.1;
    b.block(at(0.0, WALL_BOTTOM - 0.02, BUMPER - floor / 2.0), vec3(2.76, 0.06, floor), UNDERFRAME);
}

/// The side between the front door and the seam of the cab, and the strip under the cab, in the colours of the wave.
fn add_wall(b: &mut ModelBuilder, side: f32) {
    let edges = [&BLACK_BOTTOM[..], &WHITE_LOW, &WAVE_TOP, &FIELD_TOP, &FIELD_BOTTOM];
    let mut places: Vec<f32> = edges.into_iter().flatten().map(|p| p.x).collect();
    places.sort_by(f32::total_cmp);
    places.dedup_by(|a, b| (*a - *b).abs() < 0.005);
    let mut band = |(from, to): (f32, f32), low: [f32; 2], high: [f32; 2], color: Color| {
        if high[0] - low[0] < 0.0005 && high[1] - low[1] < 0.0005 {
            return;
        }
        let point = |along: f32, height: f32| at(side * HALF_WIDTH, height, along);
        let corners = [point(from, low[0]), point(to, low[1]), point(to, high[1]), point(from, high[0])];
        b.face(corners, at(side, 0.0, 0.0), color);
    };
    for pair in places.windows(2) {
        let ends = (pair[0], pair[1]);
        let read = |edge: &[Vec2]| [height_at(edge, ends.0), height_at(edge, ends.1)];
        let white = read(&WHITE_LOW);
        let black = if ends.0 < BLACK_BOTTOM[0].x - 0.001 { white } else { read(&BLACK_BOTTOM) };
        let black = [black[0].min(white[0]), black[1].min(white[1])];
        let (wave, top, bottom) = (read(&WAVE_TOP), read(&FIELD_TOP), read(&FIELD_BOTTOM));
        band(ends, [WALL_BOTTOM; 2], [1.05; 2], WHITE);
        band(ends, [1.05; 2], bottom, DOOR_BLUE);
        band(ends, bottom, top, WHITE);
        band(ends, top, wave, DOOR_BLUE);
        band(ends, wave, black, LIGHT);
        band(ends, black, white, CAB_BLACK);
        band(ends, white, [BLUE_TOP; 2], WHITE);
    }
    band((SEAM, BUMPER), [WALL_BOTTOM; 2], [1.05; 2], WHITE);
    band((SEAM, BUMPER), [1.05; 2], [CAB_BOTTOM; 2], DOOR_BLUE);
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    // Everything is given by how far ahead it is.
    let across = |along: f32| side * along;
    let mut windows = [5.046, 3.33, 1.493, -0.357, -2.484, -4.33, -6.193, -8.04].map(|along| (across(along), 1.48));
    windows[0].1 = 1.22;
    // The last window is only painted on.
    add_windows(b, side, (across(-2.58), 16.60), &windows);
    patch(b, side, (across(-2.60), 3.205), (17.40, 0.075), 0.004, 0.005, FIRST_CLASS);
    add_door_end(b, side, -side);
    add_door(b, side, across(DOOR));
    // Under the front door.
    let (front, rear) = (DOOR + DOOR_HALF + 0.06, DOOR - DOOR_HALF - 0.06);
    let corner = |along: f32, height: f32, inset: f32| at(side * (HALF_WIDTH - inset), height, along);
    let strip = |b: &mut ModelBuilder, low: (f32, f32), high: (f32, f32)| {
        let [a, c] = [low, high].map(|(height, inset)| [corner(rear, height, inset), corner(front, height, inset)]);
        b.face([a[0], a[1], c[1], c[0]], Vec3::from(wall.z_axis), WHITE);
    };
    strip(b, (0.73, 0.0), (WALL_BOTTOM, 0.0));
    strip(b, (0.53, 0.07), (0.72, 0.0));
    b.block(at(side * 1.0, 0.76, DOOR), vec3(0.66, 0.44, front - rear), UNDERFRAME);
    for (spot, color) in [(1.54, Color::srgb(0.05, 0.55, 0.35)), (1.38, BRIGHT)] {
        patch(b, side, (across(6.0), spot), (0.09, 0.09), 0.045, 0.02, color);
    }
    // Destination display, tail lamp and handle.
    patch(b, side, (across(8.50), 2.48), (0.68, 0.47), 0.02, 0.012, EDGE);
    patch(b, side, (across(8.50), 2.48), (0.60, 0.39), 0.01, 0.018, BLACK);
    for (row, width) in [0.46, 0.36, 0.50, 0.30].into_iter().enumerate() {
        patch(b, side, (across(8.50), 2.60 - row as f32 * 0.08), (width, 0.036), 0.004, 0.022, FIRST_CLASS);
    }
    patch(b, side, (across(8.30), 1.33), (0.30, 0.19), 0.01, 0.010, RED);
    patch(b, side, (across(9.0), 1.32), (0.14, 0.24), 0.01, 0.010, BLACK);
    patch(b, side, (across(9.5), 1.13), (0.14, 0.14), 0.065, 0.010, UNDERFRAME);
    // The wall hangs down over the bogie and beside the bumper.
    let hangs = |b: &mut ModelBuilder, from: f32, to: f32, cut: f32, bottom: f32| {
        let corners = [(from + cut, bottom), (to - cut, bottom), (to, WALL_BOTTOM), (from, WALL_BOTTOM)];
        b.face(corners.map(|(along, height)| corner(along, height, 0.0)), Vec3::from(wall.z_axis), WHITE);
    };
    hangs(b, 8.30, 9.90, 0.42, 0.78);
    hangs(b, 11.70, 12.38, 0.10, 0.62);
    patch(b, side, (across(12.05), 0.86), (0.12, 0.12), 0.055, 0.010, BRIGHT);

    let (rear, front) = (-7.47, 6.22);
    add_skirt(b, side, if side > 0.0 { (rear, front) } else { (-front, -rear) });
    for spot in [-6.10, -4.90, -3.0, -1.90, -0.05, 1.86, 3.39, 4.42] {
        add_joint(b, side, across(spot));
    }
    let opening = across(3.86);
    on_skirt(b, side, (opening - 0.38, opening + 0.38), 1..3, BLACK, 0.004);
    for spot in [0.87, 1.51] {
        add_grille(b, side, across(spot));
    }
}

/// A side of the cab in front of the seam.
fn add_cab(b: &mut ModelBuilder, side: f32) {
    let quarter = (side, 1.0);
    let whole = |_: f32| (SEAM, SHELL.middle());
    SHELL.fill(b, quarter, (CAB_BOTTOM, MASK_TOP), whole, LIGHT, 0.0, 0.2);
    SHELL.fill(b, quarter, (MASK_TOP, SHAPE[15].height), whole, DOOR_BLUE, 0.0, 0.2);
    SHELL.close_cab(b, quarter, SEAM, f32::INFINITY, DOOR_BLUE);
    let rear = |height: f32| SHELL.place_along(height, edge_at(&WHITE_REAR, height));
    let front = |height: f32| SHELL.place_along(height, edge_at(&WHITE_FRONT, height));
    // White from the roof down to the lamp and around the front, black behind it.
    SHELL.fill(b, quarter, (MASK_TOP, CAB_EAVE), |h| (rear(h), front(h)), WHITE, 0.004, 0.04);
    SHELL.fill(b, quarter, (2.07, MASK_TOP), |h| (rear(h), SHELL.middle()), WHITE, 0.004, 0.04);
    SHELL.fill(b, quarter, (2.33, 3.14), |h| (SEAM, rear(h)), CAB_BLACK, 0.004, 0.04);
    SHELL.fill(b, quarter, (CAB_BOTTOM + 0.02, CAB_EAVE), |_| (SEAM - 0.008, SEAM + 0.012), BLACK, 0.007, 0.5);

    let window = (side * 11.42, 2.765);
    patch(b, side, window, (0.54, 0.67), 0.09, 0.006, BRIGHT.darkened(0.4));
    patch(b, side, window, (0.50, 0.63), 0.075, 0.012, BLACK);
    patch(b, side, window, (0.42, 0.55), 0.05, 0.016, GLASS);
    // The camera that replaces a mirror.
    let camera = |out: f32| at(side * (HALF_WIDTH + out), 2.98, 10.52);
    b.tipped_cylinder(camera(-0.02), camera(0.10), 0.07, 14, WHITE.darkened(0.1), WHITE, false);
    // The rail on the corner.
    let rail =
        |along: f32, height: f32, out: f32| SHELL.point(side, 1.0, height, SHELL.place_along(height, along), out);
    b.bar(rail(12.56, 1.46, 0.05), rail(12.66, 2.28, 0.05), 0.034, WHITE);
    for (along, height) in [(12.56, 1.46), (12.66, 2.28)] {
        b.bar(rail(along, height, 0.05), rail(along, height, -0.02), 0.03, WHITE);
    }
}

/// The right (1) or left half of the front.
fn add_front(b: &mut ModelBuilder, side: f32) {
    // Points are given for the right half and mirrored for the left one.
    let paint = |b: &mut ModelBuilder, corners: [Vec2; 4], color: Color, proud: f32| {
        let [low_near, low_far, high_far, high_near] = corners;
        let mirrored = [low_far, low_near, high_near, high_far].map(|corner| vec2(-corner.x, corner.y));
        SHELL.patch_end(b, 1.0, if side > 0.0 { corners } else { mirrored }, color, proud, 3);
    };
    // White ends in a shallow V between the slots of the grilles.
    paint(b, [vec2(0.0, 1.89), vec2(0.30, 1.89), vec2(0.30, 2.07), vec2(0.0, 2.07)], WHITE, 0.004);
    paint(b, [vec2(0.30, 1.89), vec2(LID, 1.98), vec2(LID, 2.07), vec2(0.30, 2.07)], WHITE, 0.004);
    let (inner_low, outer_low) = (vec2(0.20, 1.37), vec2(1.07, 1.37));
    let (inner_high, outer_high) = (vec2(0.32, 1.89), vec2(1.09, 1.98));
    for (from, to) in [(0.05, 0.13), (0.34, 0.42), (0.63, 0.71), (0.92, 1.0)] {
        let slot = [
            inner_low.lerp(inner_high, from),
            outer_low.lerp(outer_high, from),
            outer_low.lerp(outer_high, to),
            inner_low.lerp(inner_high, to),
        ];
        paint(b, slot, BLACK, 0.009);
    }
    // The joint around the lid.
    paint(b, [vec2(0.0, 2.315), vec2(LID, 2.315), vec2(LID, 2.33), vec2(0.0, 2.33)], BLACK, 0.010);
    paint(b, [vec2(LID - 0.015, 1.36), vec2(LID, 1.36), vec2(LID, 2.315), vec2(LID - 0.015, 2.315)], BLACK, 0.010);
    // The lamp wraps around the corner: headlight above, tail light below.
    let lamp = |inset: f32| {
        move |h: f32| {
            let length = SHELL.level_at(h).length;
            (SHELL.place_along(h, length - 0.30 + inset), SHELL.place_across(h, LID + 0.012 + inset))
        }
    };
    SHELL.fill(b, (side, 1.0), (1.50, 2.08), lamp(0.0), BLACK, 0.012, 0.09);
    for (height, color, is_lit) in [(1.91, LIT, true), (1.68, TAIL_UNLIT, false)] {
        let centre = SHELL.on_end(1.0, side * 1.24, height, 0.0);
        let outward = at(side * 0.45, 0.0, 1.0).normalize();
        b.tipped_cylinder(centre - outward * 0.06, centre + outward * 0.03, 0.095, 16, BLACK, color, is_lit);
    }
    // Two panes in one dark frame.
    let pane = |inner: f32, outer: f32| if side > 0.0 { (inner, outer) } else { (-outer, -inner) };
    SHELL.panel_on_end(b, 1.0, pane(0.0, 1.11), (GLASS_BOTTOM, GLASS_TOP), BLACK, 0.006);
    SHELL.panel_on_end(b, 1.0, pane(0.035, 1.06), (2.54, 3.41), GLASS.lightened(0.08), 0.014);
    // Wiper: two arms and an upright blade by the middle.
    let on_end = |right: f32, height: f32, out: f32| SHELL.on_end(1.0, side * right, height, out);
    for apart in [0.0, 0.06] {
        b.bar(on_end(0.50 + apart, 2.42, 0.06), on_end(0.10 + apart, 3.0, 0.05), 0.02, BLACK);
    }
    b.bar(on_end(0.09, 2.66, 0.04), on_end(0.09, 3.34, 0.04), 0.022, BLACK);
    b.block(on_end(0.32, 2.43, 0.03), vec3(0.075, 0.12, 0.09), BLACK);
    for (from, to) in [(0.0, 0.16), (0.62, 1.04)] {
        b.bar(on_end(from, 2.43, 0.05), on_end(to, 2.43, 0.05), 0.028, WHITE);
    }
    // Horn on the roof.
    let horn = |along: f32| at(side * 0.52, 4.03, along);
    b.block(at(side * 0.52, 3.93, 11.52), vec3(0.12, 0.14, 0.22), DOOR_BLUE);
    b.tipped_cylinder(horn(11.32), horn(11.68), 0.075, 14, UNDERFRAME, BLACK, false);

    add_buffer(b, 1.0, side, FRONT, BUMPER_GREY);
    // Its plate is bare steel.
    let plate = rounded_rect(0.05, vec2(side * 0.875, 1.05), vec2(0.51, 0.32));
    b.slab_at(end_wall(1.0, 0.0), &plate, FRONT - 0.02, FRONT + 0.004, STEEL.lightened(0.2), true);
    add_plough(b, 1.0, side, FRONT, YELLOW);
    add_hoses(b, 1.0, side, FRONT);
    // The bumper with its two steps.
    let block = vec3(0.22, CAB_BOTTOM - 0.02 - 0.55, 0.72);
    b.block(at(side * 1.30, 0.55 + block.y / 2.0, BUMPER + 0.36), block, BUMPER_GREY);
    for height in [0.72, 1.06] {
        b.block(at(side * 1.405, height, BUMPER + 0.38), vec3(0.03, 0.20, 0.40), BLACK);
        b.block(at(side * 1.415, height - 0.08, BUMPER + 0.38), vec3(0.03, 0.03, 0.38), BRIGHT.darkened(0.4));
    }
    b.write(moved(side_wall(side, 1.41), side * 12.72, 1.235, 0.004), "SIEMENS", 0.09, BLACK, NARROW);
}

fn add_middle_of_front(b: &mut ModelBuilder) {
    // Covers what is wider than the cab above it.
    b.block(at(0.0, CAB_BOTTOM - 0.03, (SEAM + 13.02) / 2.0), vec3(2.80, 0.05, 13.02 - SEAM), BUMPER_GREY);
    b.block(at(0.0, 0.92, BUMPER + 0.1), vec3(2.5, 0.72, 0.2), UNDERFRAME);
    add_coupling(b, 1.0, FRONT);
    // Headlight over the windscreen, behind glass.
    let box_of =
        |half: f32, low: f32, high: f32| [vec2(-half, low), vec2(half, low), vec2(half, high), vec2(-half, high)];
    SHELL.patch_end(b, 1.0, box_of(0.28, GLASS_TOP + 0.02, 3.69), BLACK, 0.006, 4);
    SHELL.patch_end(b, 1.0, box_of(0.25, GLASS_TOP + 0.05, 3.66), GLASS.darkened(0.2), 0.012, 4);
    let lamp = SHELL.on_end(1.0, 0.0, 3.57, 0.0);
    let leaning = at(0.0, 0.75, 0.66);
    b.tipped_cylinder(lamp - leaning * 0.04, lamp + leaning * 0.025, 0.075, 16, BLACK, LIT, true);
    // The logo and the number follow the lid, which is bowed and leans back. Their left and right are those of someone
    // who looks at the front.
    let front = |right: f32, height: f32| {
        let place = |right: f32, height: f32| SHELL.on_end(1.0, -right, height, 0.012);
        let across = (place(right + 0.25, height) - place(right - 0.25, height)).normalize();
        let up = place(right, height + 0.08) - place(right, height - 0.08);
        let out = across.cross(up).normalize();
        glam::Affine3A::from_mat3_translation(
            glam::Mat3::from_cols(across, out.cross(across), out),
            place(right, height) + out * 0.008,
        )
    };
    b.picture(front(0.0, 2.10), Picture::CeskeDrahy, 0.36, DARK);
    b.write(front(0.70, 2.17), "80-90 010-0", 0.13, DARK, NARROW);
}

/// The roof between the ribbed one and the cab, which gets lower.
fn add_roof(b: &mut ModelBuilder) {
    const PIECES: usize = 10;
    const RIDGE: [Vec2; 6] = [
        vec2(ROOF_END, ROOF_TOP),
        vec2(10.60, 4.04),
        vec2(10.95, 4.01),
        vec2(11.25, 3.97),
        vec2(11.55, 3.93),
        vec2(SEAM, CAB_TOP),
    ];
    let point = |ridge: Vec2, i: usize| {
        let share = (ridge.x - ROOF_END) / (SEAM - ROOF_END);
        let (eave, width) = (lerp(EAVE, CAB_EAVE, share), lerp(EAVE_WIDTH, HALF_WIDTH, share));
        let (sin, cos) = (FRAC_PI_2 * i as f32 / PIECES as f32).sin_cos();
        // The roof of the cab is flat above its last level.
        let flat = lerp(ROOF_TOP, SHAPE[15].height, share);
        vec3(cos.max(0.0).powf(0.8) * width, (eave + sin * (ridge.y - eave)).min(flat), ridge.x)
    };
    for pair in RIDGE.windows(2) {
        for side in [-1.0, 1.0] {
            let place = |p: Vec3| at(side * p.x, p.y, p.z);
            for i in 0..PIECES {
                let corners = [point(pair[0], i), point(pair[1], i), point(pair[1], i + 1), point(pair[0], i + 1)];
                let across = corners[3] - corners[0];
                b.face(corners.map(place), at(side * (across.y + 0.001), -across.x, 0.0), DOOR_BLUE);
            }
            // The white band under it.
            let foot = |ridge: Vec2| at(side * HALF_WIDTH, BLUE_TOP, ridge.x);
            let edge = pair.iter().map(|ridge| place(point(*ridge, 0))).collect::<Vec<_>>();
            b.face([foot(pair[0]), foot(pair[1]), edge[1], edge[0]], at(side, 0.0, 0.0), WHITE);
        }
    }
    // The same between the front door and there.
    for side in [-1.0, 1.0] {
        let band = |along: f32| [at(side * HALF_WIDTH, BLUE_TOP, along), at(side * EAVE_WIDTH, EAVE, along)];
        let ([low, high], [next_low, next_high]) = (band(BANDS_END), band(ROOF_END));
        b.face([low, next_low, next_high, high], at(side, 0.0, 0.0), WHITE);
    }
    // Aerials.
    for (along, foot, top, radius) in [(11.72, 3.88, 4.26, 0.025), (9.90, 4.03, 4.20, 0.05), (0.0, 4.03, 4.15, 0.06)] {
        b.cylinder(at(0.0, foot, along), at(0.0, top, along), radius, 10, BRIGHT);
    }
    b.block(at(0.0, 4.10, 7.75), vec3(0.5, 0.14, 0.40), BRIGHT.darkened(0.3));
}

fn add_text(b: &mut ModelBuilder, side: f32) {
    let on_wall = |along: f32, y: f32| moved(side_wall(side, HALF_WIDTH), side * along, y, 0.015);
    // Read from the left on both sides.
    let right = |along: f32, x: f32, y: f32| moved(on_wall(along, y), x, 0.0, 0.0);
    b.picture(right(-7.4, -0.9, 1.475), Picture::CeskeDrahy, 0.74, DARK);
    b.write(right(-7.4, -0.44, 1.47), "České dráhy", 0.27, LIGHT, NARROW.left());
    b.write(right(-7.4, -0.44, 1.26), "Národní dopravce", 0.115, DARK, NARROW.left());
    b.write(right(4.2, 0.2, 1.44), "Comfort", 0.32, LIGHT, NARROW.right());
    b.write(right(4.2, 0.2, 1.44), "Jet", 0.36, DARK, NARROW.left());
    b.write(on_wall(0.0, 1.07), "CZ-ČD  73 54 80-90 010-0  Afmpz", 0.12, BLACK, NARROW);
    for door in [DOOR, -super::DOOR] {
        write_on_door(b, side, side * door, "1", "11–54");
    }
}
