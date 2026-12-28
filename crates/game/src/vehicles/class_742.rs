//! ČKD T 466.2, class 742 "Kocour": a diesel for shunting and light trains, with one cab across a high hood.
//! Heights are above the rail top, lengths from the middle, the cab is nearer to the front. From the maker's
//! drawing: 13.58 m over buffers, frame 12.3 m, pivots 6.7 m and axles 2.4 m apart, wheels of 1 m, buffers
//! 1.045 m high. The rest is measured on that drawing, widths and colours on a photograph of 742 107-6.

use crate::lettering::Style;
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, ahead, aside, cargo_logo};
use bevy::color::Color;
use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};
use sim::math::lerp;
use std::f32::consts::PI;
use std::sync::LazyLock;

use super::shunter_parts::{add_end_gear, add_lamp, add_louvre, add_rail, add_steps, build_bogie};

pub const LENGTH: f32 = 13.58;
pub const HALF_FRAME: f32 = 6.15;
pub const FRAME_TOP: f32 = 1.64;
pub(super) const CAB_FRONT: f32 = 4.32;
pub(super) const CAB_BACK: f32 = 2.37;
const HOOD_END: f32 = 5.98;
const HOOD_WIDTH: f32 = 0.95;
/// Colours change at these heights: red, yellow, red, and grey under the roof.
const YELLOW_FROM: f32 = 2.12;
const YELLOW_TO: f32 = 2.74;
const WALL_TOP: f32 = 3.63;
const EAVE: f32 = 3.58;
/// Where the grey band ends and the roof begins, as (half width, height).
const GUTTER: Vec2 = vec2(0.89, 3.95);
const SHOULDER: Vec2 = vec2(0.62, 4.09);
const ROOF_TOP: f32 = 4.12;
const RED: Color = Color::srgb_u8(0xb3, 0x2a, 0x26);
const YELLOW: Color = Color::srgb_u8(0xee, 0xb5, 0x2f);
const GREY: Color = Color::srgb_u8(0x8b, 0x91, 0x7c);
const ROOF: Color = Color::srgb_u8(0x5f, 0x46, 0x3c);
const FRAME: Color = Color::srgb_u8(0x85, 0x86, 0x72);
const RAIL: Color = Color::srgb_u8(0x54, 0x46, 0x3c);
const DARK: Color = Color::srgb(0.15, 0.14, 0.14);
const GLASS: Color = Color::srgb(0.17, 0.22, 0.24);
const PLATE: Color = Color::srgb_u8(0xc4, 0x2a, 0x26);
const WOOD: Color = Color::srgb_u8(0xa9, 0x7c, 0x4c);
const WHITE: Color = Color::srgb(0.90, 0.90, 0.88);
/// Half width of the cab, whose walls lean a little.
pub(super) fn cab_width(height: f32) -> f32 {
    1.50 - (height - FRAME_TOP) * 0.03
}

pub fn build() -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, 2.4, 0.5, FRAME)));
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: None }
}

fn build_body(b: &mut ModelBuilder) {
    // The hood goes on to both sides of the cab, the roof over it too.
    add_hood(b, CAB_FRONT, HOOD_END);
    add_hood(b, -HOOD_END, CAB_BACK);
    add_hood_roof(b);
    add_cab(b);
    for side in [-1.0, 1.0] {
        add_hood_side(b, side);
    }
    for end in [-1.0, 1.0] {
        add_end(b, end);
    }
    add_frame(b, FRAME, RAIL, WOOD, FRAME);
    add_tank(b, FRAME);
}

/// The colours of the hood from the bottom up, as (bottom, top, colour).
const BANDS: [(f32, f32, Color); 3] =
    [(FRAME_TOP, YELLOW_FROM, RED), (YELLOW_FROM, YELLOW_TO, YELLOW), (YELLOW_TO, WALL_TOP, RED)];

fn add_hood(b: &mut ModelBuilder, from: f32, to: f32) {
    for side in [-1.0, 1.0] {
        for (bottom, top, color) in BANDS {
            b.face(
                [
                    at(side * HOOD_WIDTH, bottom, from),
                    at(side * HOOD_WIDTH, bottom, to),
                    at(side * HOOD_WIDTH, top, to),
                    at(side * HOOD_WIDTH, top, from),
                ],
                at(side, 0.0, 0.0),
                color,
            );
        }
        b.face(
            [
                at(side * HOOD_WIDTH, WALL_TOP, from),
                at(side * HOOD_WIDTH, WALL_TOP, to),
                at(side * GUTTER.x, GUTTER.y, to),
                at(side * GUTTER.x, GUTTER.y, from),
            ],
            at(side, 0.0, 0.0),
            GREY,
        );
    }
}

fn add_hood_roof(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let on = |p: Vec2, along: f32| at(side * p.x, p.y, along);
        let ridge = vec2(0.0, ROOF_TOP);
        for (low, high) in [(GUTTER, SHOULDER), (SHOULDER, ridge)] {
            b.face(
                [on(low, -HOOD_END), on(low, HOOD_END), on(high, HOOD_END), on(high, -HOOD_END)],
                at(side * 0.3, 1.0, 0.0),
                ROOF,
            );
        }
        for end in [-1.0, 1.0] {
            for (bottom, top, color) in BANDS {
                b.face(
                    [
                        at(0.0, bottom, end * HOOD_END),
                        at(side * HOOD_WIDTH, bottom, end * HOOD_END),
                        at(side * HOOD_WIDTH, top, end * HOOD_END),
                        at(0.0, top, end * HOOD_END),
                    ],
                    at(0.0, 0.0, end),
                    color,
                );
            }
            b.face(
                [
                    at(0.0, WALL_TOP, end * HOOD_END),
                    at(side * HOOD_WIDTH, WALL_TOP, end * HOOD_END),
                    on(GUTTER, end * HOOD_END),
                    at(0.0, GUTTER.y, end * HOOD_END),
                ],
                at(0.0, 0.0, end),
                GREY,
            );
            b.face(
                [
                    at(0.0, GUTTER.y, end * HOOD_END),
                    on(GUTTER, end * HOOD_END),
                    on(SHOULDER, end * HOOD_END),
                    at(0.0, ROOF_TOP, end * HOOD_END),
                ],
                at(0.0, 0.0, end),
                GREY,
            );
        }
        // Hoops where the sections of the hood meet.
        for spot in [4.76, 2.16, -2.89, -4.84] {
            b.bar(at(side * HOOD_WIDTH, FRAME_TOP, spot), at(side * HOOD_WIDTH, WALL_TOP, spot), 0.025, DARK);
            b.bar(at(side * HOOD_WIDTH, WALL_TOP, spot), on(GUTTER, spot), 0.05, GREY.darkened(0.15));
            b.bar(on(GUTTER, spot), on(SHOULDER, spot), 0.05, ROOF.darkened(0.2));
        }
    }
    // Exhaust, horns, and the fans over the radiators.
    b.block(at(0.0, 4.27, 1.25), vec3(0.46, 0.34, 0.42), DARK);
    b.bar(at(0.0, ROOF_TOP, 2.6), at(0.0, 4.30, 2.6), 0.05, DARK);
    for end in [-1.0, 1.0] {
        b.cylinder(at(0.1 * end, 4.30, 2.6), at(0.1 * end, 4.30, 2.6 + end * 0.42), 0.04, 10, DARK);
        b.cylinder(at(0.1 * end, 4.30, 2.6 + end * 0.38), at(0.1 * end, 4.30, 2.6 + end * 0.46), 0.10, 12, DARK);
    }
    b.block(at(0.0, 4.16, -3.87), vec3(1.45, 0.14, 1.90), GREY.darkened(0.1));
    for spot in [-3.40, -4.34] {
        b.cylinder(at(0.0, 4.2, spot), at(0.0, 4.25, spot), 0.42, 20, DARK);
        for i in 0..4 {
            let way = Quat::from_rotation_y(PI * i as f32 / 4.0) * Vec3::X * 0.40;
            b.bar(at(0.0, 4.26, spot) - way, at(0.0, 4.26, spot) + way, 0.02, GREY);
        }
    }
    b.block(at(0.0, 4.13, -0.85), vec3(0.9, 0.05, 2.85), ROOF.lightened(0.06));
    b.cylinder(at(0.3, ROOF_TOP, 5.3), at(0.3, ROOF_TOP + 0.22, 5.3), 0.025, 8, DARK);
}

/// Doors, louvres and the shutters of the radiators, which are painted like the wall behind them.
fn add_hood_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HOOD_WIDTH);
    let x = |along: f32| side * along;
    for seam in [1.60, 1.05, 0.59, 0.13, -0.39, -0.86, -1.35, -1.84, -2.32, -5.38, 5.30] {
        b.block_at(
            moved(wall, x(seam), (FRAME_TOP + WALL_TOP) / 2.0, 0.002),
            vec3(0.014, WALL_TOP - FRAME_TOP - 0.12, 0.014),
            DARK,
        );
    }
    for spot in [0.82, -0.62, -1.10, -1.60, -2.08, -2.60, 5.62, -5.12, -5.66, 4.54] {
        let width = if spot == 4.54 { 0.20 } else { 0.28 };
        add_louvre(b, moved(wall, x(spot), 3.22, 0.0), width, 0.46, RED.darkened(0.35));
    }
    // Tall ones beside the cab.
    for spot in [1.86, 1.33] {
        add_louvre(b, moved(wall, x(spot), 2.75, 0.0), 0.30, 1.45, RED.darkened(0.45));
    }
    const LOW: f32 = 2.36;
    const HIGH: f32 = 3.51;
    const SLATS: i32 = 9;
    const PITCH: f32 = (HIGH - LOW) / SLATS as f32;
    for spot in [-3.44, -4.33] {
        b.block_at(
            moved(wall, x(spot), (LOW + HIGH) / 2.0, 0.01),
            vec3(0.90, HIGH - LOW + 0.04, 0.04),
            RED.darkened(0.4),
        );
        for i in 0..SLATS {
            let height = LOW + (i as f32 + 0.5) * PITCH;
            b.block_at(
                moved(wall, x(spot), height, 0.035),
                vec3(0.84, PITCH * 0.82, 0.03),
                if height < YELLOW_TO { YELLOW } else { RED },
            );
        }
    }
}

fn add_cab(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let bottom = cab_width(FRAME_TOP);
        let top = cab_width(EAVE);
        b.face(
            [
                at(side * bottom, FRAME_TOP, CAB_BACK),
                at(side * bottom, FRAME_TOP, CAB_FRONT),
                at(side * top, EAVE, CAB_FRONT),
                at(side * top, EAVE, CAB_BACK),
            ],
            at(side, 0.0, 0.0),
            RED,
        );
        for (spot, end) in [(CAB_FRONT, 1.0), (CAB_BACK, -1.0)] {
            // Beside the hood, and up to the slope of the roof.
            b.face(
                [
                    at(side * HOOD_WIDTH, FRAME_TOP, spot),
                    at(side * bottom, FRAME_TOP, spot),
                    at(side * top, EAVE, spot),
                    at(side * HOOD_WIDTH, EAVE, spot),
                ],
                at(0.0, 0.0, end),
                RED,
            );
            b.face(
                [
                    at(side * HOOD_WIDTH, EAVE, spot),
                    at(side * top, EAVE, spot),
                    at(side * GUTTER.x, GUTTER.y - 0.02, spot),
                    at(side * GUTTER.x, EAVE, spot),
                ],
                at(0.0, 0.0, end),
                RED,
            );
            add_pane(b, end_wall(end, end * spot), -side * end * 1.20, 3.10, 0.36, 0.78);
        }
        // The roof slopes down from the hood and stands out over the windows.
        let edge = vec2(1.56, 3.55);
        let start = vec2(GUTTER.x - 0.02, GUTTER.y + 0.02);
        let from = CAB_BACK - 0.08;
        let to = CAB_FRONT + 0.08;
        let on = |p: Vec2, along: f32, down: f32| at(side * p.x, p.y - down, along);
        b.face(
            [on(start, from, 0.0), on(start, to, 0.0), on(edge, to, 0.0), on(edge, from, 0.0)],
            at(side * 0.5, 1.0, 0.0),
            ROOF,
        );
        b.face(
            [on(start, from, 0.05), on(start, to, 0.05), on(edge, to, 0.05), on(edge, from, 0.05)],
            at(side * -0.5, -1.0, 0.0),
            DARK,
        );
        b.face(
            [on(edge, from, 0.0), on(edge, to, 0.0), on(edge, to, 0.05), on(edge, from, 0.05)],
            at(side, 0.0, 0.0),
            ROOF.darkened(0.2),
        );
        for (spot, end) in [(to, 1.0), (from, -1.0)] {
            b.face(
                [on(start, spot, 0.0), on(edge, spot, 0.0), on(edge, spot, 0.05), on(start, spot, 0.05)],
                at(0.0, 0.0, end),
                ROOF.darkened(0.2),
            );
        }
        let wall = side_wall(side, cab_width(3.1));
        for (spot, width) in [(3.94, 0.50), (3.345, 0.47), (2.75, 0.50)] {
            add_pane(b, wall, side * spot, 3.11, width, 0.76);
        }
        for spot in [3.63, 3.06] {
            b.block_at(moved(wall, side * spot, 3.11, 0.04), vec3(0.03, 0.84, 0.08), ROOF);
        }
        // A little awning over the middle window, ribs and the number under them.
        b.block_at(
            moved(wall, side * 3.345, 3.56, 0.10) * Affine3A::from_rotation_x(0.5),
            vec3(0.62, 0.03, 0.24),
            ROOF,
        );
        let lower = side_wall(side, cab_width(2.2));
        for height in [1.86, 2.04, 2.22, 2.40, 2.56] {
            b.block_at(moved(lower, side * 3.345, height, 0.0), vec3(1.86, 0.035, 0.05), RED.darkened(0.12));
        }
        b.block_at(moved(lower, side * 3.345, 2.13, 0.015), vec3(0.88, 0.23, 0.05), WHITE.darkened(0.1));
        b.block_at(moved(lower, side * 3.345, 2.13, 0.02), vec3(0.84, 0.19, 0.05), PLATE);
        b.block_at(moved(lower, side * 3.345, 2.42, 0.02), vec3(0.25, 0.23, 0.05), WHITE);
    }
}

/// A window with a thin frame. Without a back, so that one can look out from inside.
fn add_pane(b: &mut ModelBuilder, wall: Affine3A, x: f32, y: f32, width: f32, height: f32) {
    b.slab_at(
        wall,
        &rounded_rect(0.07, vec2(x, y), vec2(width + 0.05, height + 0.05)),
        0.0,
        0.012,
        WHITE.darkened(0.25),
        false,
    );
    b.slab_at(wall, &rounded_rect(0.06, vec2(x, y), vec2(width, height)), 0.0, 0.02, GLASS, false);
}

fn add_end(b: &mut ModelBuilder, end: f32) {
    let wall = end_wall(end, HOOD_END);
    b.block_at(
        moved(wall, 0.0, (FRAME_TOP + WALL_TOP) / 2.0, 0.0),
        vec3(0.014, WALL_TOP - FRAME_TOP - 0.1, 0.02),
        DARK,
    );
    add_lamp(b, wall, end, 0.0, 3.80, 0.13, false);
    for side in [-1.0, 1.0] {
        add_lamp(b, wall, end, side * 0.74, 2.11, 0.115, false);
        add_lamp(b, wall, end, side * 0.74, 1.85, 0.115, true);
    }
    add_rail(b, RAIL, &[wall.transform_point3(vec3(0.12, 2.98, 0.06)), wall.transform_point3(vec3(0.55, 2.98, 0.06))]);
    b.block_at(moved(wall, -0.62, 3.48, 0.01), vec3(0.28, 0.25, 0.02), WHITE);
    add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, 1.045, None);
    b.block(at(0.0, 1.50, end * (HALF_FRAME + 0.015)), vec3(0.92, 0.19, 0.03), PLATE);
    // The plough leans forward and has rusted where the paint has gone.
    let rust = Color::srgb_u8(0x6b, 0x4a, 0x3a);
    for side in [-1.0, 1.0] {
        let blade = |right: f32, up: f32, forward: f32| at(side * right, up, end * forward);
        b.face(
            [blade(0.0, 0.80, 6.05), blade(1.30, 0.80, 5.90), blade(1.42, 0.16, 6.12), blade(0.0, 0.16, 6.38)],
            at(0.0, 0.0, end),
            rust,
        );
        b.face(
            [blade(0.0, 0.80, 6.04), blade(1.30, 0.80, 5.89), blade(1.42, 0.16, 6.11), blade(0.0, 0.16, 6.37)],
            at(0.0, 0.0, -end),
            rust.darkened(0.3),
        );
    }
}

/// The frame with walkways, steps at its corners and railings.
pub fn add_frame(b: &mut ModelBuilder, frame: Color, rail: Color, tread: Color, headstock: Color) {
    const HALF: f32 = 1.50;
    const BOTTOM: f32 = 1.20;
    const INNER: f32 = 5.30;
    // Up to the underside of the walkway. Two faces at one height would show through each other in turns.
    b.block(
        at(0.0, (BOTTOM + FRAME_TOP - 0.04) / 2.0, 0.0),
        vec3(2.0 * HALF, FRAME_TOP - 0.04 - BOTTOM, 2.0 * INNER),
        frame,
    );
    b.block(
        at(0.0, FRAME_TOP - 0.02, 0.0),
        vec3(2.0 * HALF + 0.06, 0.04, 2.0 * HALF_FRAME - 0.01),
        frame.darkened(0.35),
    );
    b.block(
        at(0.0, (BOTTOM + FRAME_TOP) / 2.0 - 0.02, 0.0),
        vec3(2.3, FRAME_TOP - BOTTOM - 0.04, 2.0 * HALF_FRAME - 0.1),
        DARK,
    );
    for end in [-1.0, 1.0] {
        b.block(at(0.0, 1.22, end * (HALF_FRAME - 0.18)), vec3(2.0 * HALF, 0.82, 0.36), headstock);
        for side in [-1.0, 1.0] {
            add_steps(b, side, end * 5.55, 0.46, &[0.42, 0.82, 1.22], [headstock, tread], 1.46);
            // Around the corner of the platform, with a gap for the steps.
            let corner = |right: f32, up: f32, along: f32| at(side * right, up, end * along);
            add_rail(
                b,
                rail,
                &[
                    corner(1.46, 0.9, 5.84),
                    corner(1.46, 2.73, 5.84),
                    corner(1.46, 2.73, 6.10),
                    corner(0.42, 2.73, 6.10),
                    corner(0.42, FRAME_TOP, 6.10),
                ],
            );
            add_rail(b, rail, &[corner(1.46, FRAME_TOP, 6.10), corner(1.46, 2.73, 6.10)]);
            add_rail(b, rail, &[corner(1.46, 2.16, 5.84), corner(1.46, 2.16, 6.10), corner(0.42, 2.16, 6.10)]);
        }
    }
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF);
        let fence = |b: &mut ModelBuilder, from: f32, to: f32, posts: i32| {
            add_rail(
                b,
                rail,
                &[
                    at(side * 1.46, 1.0, from),
                    at(side * 1.46, 2.73, from),
                    at(side * 1.46, 2.73, to),
                    at(side * 1.46, FRAME_TOP, to),
                ],
            );
            add_rail(b, rail, &[at(side * 1.46, 2.16, from), at(side * 1.46, 2.16, to)]);
            for i in 1..posts {
                let along = lerp(from, to, i as f32 / posts as f32);
                add_rail(b, rail, &[at(side * 1.46, FRAME_TOP, along), at(side * 1.46, 2.73, along)]);
            }
        };
        fence(b, -5.26, CAB_BACK - 0.12, 8);
        fence(b, 5.26, CAB_FRONT + 0.12, 1);
        // Pressed ribs, with the jacking points between them.
        for spot in [-4.35, -2.05, 0.0, 2.05, 4.35] {
            for height in [1.29, 1.40, 1.51] {
                b.block_at(moved(wall, spot, height, 0.0), vec3(1.20, 0.03, 0.03), frame.darkened(0.18));
            }
        }
        for end in [-1.0, 1.0] {
            b.cylinder(
                wall.transform_point3(vec3(end * 3.35, 1.41, -0.05)),
                wall.transform_point3(vec3(end * 3.35, 1.41, 0.07)),
                0.11,
                14,
                frame.darkened(0.12),
            );
        }
    }
}

pub fn add_tank(b: &mut ModelBuilder, color: Color) {
    for side in [-1.0, 1.0] {
        // Its lower half slopes inwards.
        let point = |right: f32, up: f32, along: f32| at(side * right, up, along);
        const LONG: f32 = 0.98;
        b.face(
            [point(1.36, 1.03, -LONG), point(1.36, 1.03, LONG), point(1.36, 0.45, LONG), point(1.36, 0.45, -LONG)],
            at(side, 0.0, 0.0),
            color,
        );
        b.face(
            [point(1.36, 0.45, -LONG), point(1.36, 0.45, LONG), point(1.10, 0.27, LONG), point(1.10, 0.27, -LONG)],
            at(side, -1.0, 0.0),
            color.darkened(0.2),
        );
        b.face(
            [point(1.36, 1.03, -LONG), point(1.36, 1.03, LONG), point(0.0, 1.10, LONG), point(0.0, 1.10, -LONG)],
            Vec3::Y,
            color.darkened(0.1),
        );
        for end in [-1.0, 1.0] {
            b.face(
                [
                    point(0.0, 1.03, end * LONG),
                    point(1.36, 1.03, end * LONG),
                    point(1.36, 0.45, end * LONG),
                    point(0.0, 0.45, end * LONG),
                ],
                at(0.0, 0.0, end),
                color.darkened(0.1),
            );
            b.face(
                [
                    point(0.0, 0.45, end * LONG),
                    point(1.36, 0.45, end * LONG),
                    point(1.10, 0.27, end * LONG),
                    point(0.0, 0.27, end * LONG),
                ],
                at(0.0, 0.0, end),
                color.darkened(0.1),
            );
            b.cylinder(point(1.36, 0.58, end * 0.66), point(1.39, 0.58, end * 0.66), 0.07, 12, color.darkened(0.3));
        }
    }
    b.block(at(0.0, 1.12, 0.0), vec3(2.2, 0.16, 2.6), DARK);
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.86);
    const LEFT: Color = Color::srgb_u8(0x1d, 0x2f, 0x63);
    const RIGHT: Color = Color::srgb_u8(0x1f, 0x86, 0xc8);
    for side in [-1.0, 1.0] {
        let lower = side_wall(side, cab_width(2.2));
        let turn = aside(side);
        b.write(
            facing(lower.transform_point3(vec3(side * 3.345, 2.13, 0.052)), turn),
            "742 107-6",
            0.17,
            WHITE,
            NARROW,
        );
        cargo_logo(b, facing(lower.transform_point3(vec3(side * 3.345, 2.42, 0.052)), turn), 0.19, LEFT, RIGHT);
        b.write(
            facing(lower.transform_point3(vec3(side * 3.345 + 0.35, 1.74, 0.03)), turn),
            "SOKV OSTRAVA",
            0.06,
            WHITE,
            NARROW,
        );
        b.write(
            facing(side_wall(side, 1.50).transform_point3(vec3(side * 1.05, 1.56, 0.025)), turn),
            "CZ-ČDC 92 54 2 742 107-6",
            0.12,
            WHITE,
            NARROW,
        );
    }
    for end in [-1.0, 1.0] {
        b.write(facing(at(0.0, 1.50, end * (HALF_FRAME + 0.035)), ahead(end)), "742 107-6", 0.16, WHITE, NARROW);
        cargo_logo(
            b,
            facing(end_wall(end, HOOD_END).transform_point3(vec3(-0.62, 3.48, 0.025)), ahead(end)),
            0.22,
            LEFT,
            RIGHT,
        );
    }
}
