//! Class 742.7 of ČD Cargo: class 742 rebuilt by CZ LOKO with a low hood and a tower cab. Frame, bogies and
//! lengths are those of class 742; everything above the frame is measured on one photograph of the right side,
//! with the four axles as the scale. The cab is nearer to the front.

use crate::lettering::Style;
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, ahead, aside, cargo_logo};
use bevy::color::Color;
use glam::{vec2, vec3};
use std::sync::LazyLock;

use super::class_742::{FRAME_TOP, HALF_FRAME, LENGTH, add_frame, add_tank};
use super::shunter_parts::{add_end_gear, add_lamp, add_louvre, add_rail, build_bogie};

pub(super) const CAB_FRONT: f32 = 4.25;
pub(super) const CAB_BACK: f32 = 1.95;
/// The walls of the cab lean inwards above this.
pub(super) const WAIST: f32 = 3.05;
const CAB_TOP: f32 = 3.90;
const HOOD_END: f32 = 5.95;
const HOOD_WIDTH: f32 = 1.02;
const HOOD_TOP: f32 = 3.34;
const LIGHT: Color = Color::srgb_u8(0x16, 0x96, 0xd2);
const NAVY: Color = Color::srgb_u8(0x14, 0x3f, 0x74);
const FRAME: Color = Color::srgb_u8(0x54, 0x54, 0x4f);
const RAIL: Color = Color::srgb_u8(0x3c, 0x3e, 0x40);
const DARK: Color = Color::srgb(0.13, 0.13, 0.14);
const GLASS: Color = Color::srgb(0.15, 0.20, 0.24);
const SILVER: Color = Color::srgb(0.68, 0.68, 0.66);
const YELLOW: Color = Color::srgb_u8(0xe9, 0xb5, 0x2a);
const PLATE: Color = Color::srgb_u8(0xc4, 0x2a, 0x26);
const WHITE: Color = Color::srgb(0.93, 0.94, 0.95);
pub(super) fn cab_width(height: f32) -> f32 {
    1.49 - f32::max(0.0, height - WAIST) * 0.36
}

pub fn build() -> VehicleModel {
    static BOGIE: LazyLock<Model> =
        LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, 2.4, 0.5, FRAME.lightened(0.08))));
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: None }
}

fn build_body(b: &mut ModelBuilder) {
    add_hood(b);
    add_cab(b);
    for end in [-1.0, 1.0] {
        add_end(b, end);
    }
    add_frame(b, FRAME, RAIL, YELLOW, FRAME);
    add_tank(b, FRAME.darkened(0.05));
    for side in [-1.0, 1.0] {
        // Air tank along the frame.
        b.cylinder(at(side * 1.42, 1.36, -0.95), at(side * 1.42, 1.36, 1.05), 0.16, 16, SILVER);
        b.block(at(side * 1.53, 1.60, 0.0), vec3(0.02, 0.03, 10.5), FRAME.darkened(0.2));
    }
}

fn add_hood(b: &mut ModelBuilder) {
    let section = |b: &mut ModelBuilder, from: f32, to: f32, top: f32| {
        b.block(
            at(0.0, (FRAME_TOP + top) / 2.0, (from + to) / 2.0),
            vec3(2.0 * HOOD_WIDTH, top - FRAME_TOP, to - from),
            LIGHT,
        )
    };
    section(b, CAB_FRONT, HOOD_END, HOOD_TOP);
    section(b, -HOOD_END, CAB_BACK, HOOD_TOP);
    // Higher over the engine, with sloping ends.
    for side in [-1.0, 1.0] {
        b.slab_at(
            side_wall(side, HOOD_WIDTH),
            &[
                vec2(side * 0.35, HOOD_TOP - 0.01),
                vec2(side * -0.10, 3.50),
                vec2(side * -4.00, 3.50),
                vec2(side * -4.20, HOOD_TOP - 0.01),
            ],
            -HOOD_WIDTH,
            0.004,
            LIGHT.lightened(0.05),
            true,
        );
    }
    for i in 0..2 {
        let spot = -2.75 - i as f32 * 0.95;
        b.cylinder(at(0.0, 3.48, spot), at(0.0, 3.54, spot), 0.42, 20, DARK);
    }
    // Exhaust close to the cab.
    b.tipped_cylinder(at(0.45, HOOD_TOP, 1.55), at(0.45, 4.22, 1.55), 0.13, 14, SILVER, DARK, false);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HOOD_WIDTH);
        let beam = |b: &mut ModelBuilder, along: f32, height: f32, width: f32, tall: f32, proud: f32, color: Color| {
            b.block_at(moved(wall, side * along, height, proud / 2.0), vec3(width, tall, proud), color)
        };
        for seam in [0.35, -0.75, -1.55, -2.55, -4.02, -4.85, 5.10] {
            beam(b, seam, 2.48, 0.016, 1.60, 0.012, LIGHT.darkened(0.5));
        }
        beam(b, -3.28, 2.48, 1.26, 1.38, 0.02, LIGHT.darkened(0.25));
        add_louvre(b, moved(wall, side * -3.28, 2.48, 0.02), 1.14, 1.26, DARK.lightened(0.06));
        for (spot, height, width, tall) in [
            (-1.95, 2.98, 0.40, 0.46),
            (-4.45, 2.30, 0.45, 0.45),
            (-5.40, 2.52, 0.62, 1.25),
            (1.40, 2.30, 0.32, 0.46),
            (0.95, 2.30, 0.32, 0.46),
            (4.72, 1.98, 0.55, 0.36),
            (0.30, 2.98, 0.20, 0.34),
        ] {
            add_louvre(b, moved(wall, side * spot, height, 0.0), width, tall, LIGHT.darkened(0.35));
        }
        // Eyes to lift the covers by.
        for spot in [1.45, 0.55, -0.95, -1.75, -4.45, -5.45, 5.35] {
            for height in [1.86, 3.20] {
                beam(b, spot + 0.25, height, 0.07, 0.10, 0.03, SILVER);
            }
        }
    }
}

fn add_cab(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        let wide = cab_width(WAIST);
        let narrow = cab_width(CAB_TOP);
        let way = at(side, 0.0, 0.0);
        b.face(
            [
                at(side * wide, FRAME_TOP, CAB_BACK),
                at(side * wide, FRAME_TOP, CAB_FRONT),
                at(side * wide, WAIST, CAB_FRONT),
                at(side * wide, WAIST, CAB_BACK),
            ],
            way,
            NAVY,
        );
        b.face(
            [
                at(side * wide, WAIST, CAB_BACK),
                at(side * wide, WAIST, CAB_FRONT),
                at(side * narrow, CAB_TOP, CAB_FRONT),
                at(side * narrow, CAB_TOP, CAB_BACK),
            ],
            way,
            NAVY,
        );
        for (spot, end) in [(CAB_FRONT, 1.0), (CAB_BACK, -1.0)] {
            b.face(
                [
                    at(0.0, FRAME_TOP, spot),
                    at(side * wide, FRAME_TOP, spot),
                    at(side * wide, WAIST, spot),
                    at(0.0, WAIST, spot),
                ],
                at(0.0, 0.0, end),
                NAVY,
            );
            b.face(
                [
                    at(0.0, WAIST, spot),
                    at(side * wide, WAIST, spot),
                    at(side * narrow, CAB_TOP, spot),
                    at(0.0, CAB_TOP, spot),
                ],
                at(0.0, 0.0, end),
                NAVY,
            );
            // Over the hood, and lower down beside it.
            let wall = end_wall(end, end * spot);
            b.slab_at(wall, &rounded_rect(0.05, vec2(side * 0.595, 3.62), vec2(1.13, 0.44)), 0.0, 0.012, DARK, false);
            b.slab_at(wall, &rounded_rect(0.04, vec2(side * 0.595, 3.62), vec2(1.07, 0.38)), 0.0, 0.02, GLASS, false);
            b.slab_at(wall, &rounded_rect(0.05, vec2(side * 1.25, 2.90), vec2(0.32, 0.70)), 0.0, 0.02, GLASS, false);
        }
        // Three panes in the leaning wall, with thin posts between them.
        let on = |along: f32, height: f32, proud: f32| at(side * (cab_width(height) + proud), height, along);
        let pane = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, high: f32, proud: f32, color: Color| {
            b.face([on(from, low, proud), on(to, low, proud), on(to, high, proud), on(from, high, proud)], way, color)
        };
        pane(b, 2.00, 4.20, 3.08, 3.84, 0.006, DARK);
        for spot in [2.05, 2.79, 3.53] {
            pane(b, spot, spot + 0.64, 3.11, 3.81, 0.012, GLASS);
        }
    }
    // The roof stands out like a visor, with the air conditioning on it.
    b.block(at(0.0, CAB_TOP + 0.09, 3.10), vec3(2.62, 0.20, 2.50), NAVY);
    b.block(at(0.0, CAB_TOP + 0.21, 3.10), vec3(2.3, 0.06, 2.3), NAVY.darkened(0.15));
    b.block(at(0.0, 4.22, 3.30), vec3(1.0, 0.24, 0.85), Color::srgb_u8(0xd9, 0xd4, 0xc6));
    for (across, spot) in [(0.5, 2.4), (-0.5, 2.4)] {
        b.cylinder(at(across, 4.1, spot), at(across, 4.34, spot), 0.025, 8, DARK);
    }
    for way in [-1.0, 1.0] {
        b.cylinder(at(-0.75, 4.20, 4.0), at(-0.75, 4.20, 4.0 + way * 0.28), 0.06, 10, DARK);
    }
}

fn add_end(b: &mut ModelBuilder, end: f32) {
    let wall = end_wall(end, HOOD_END);
    let beam = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, x, y, proud / 2.0), vec3(width, height, proud), color)
    };
    beam(b, 0.0, 2.05, 0.60, 0.80, 0.02, DARK);
    beam(b, 0.0, 2.90, 0.70, 0.60, 0.012, LIGHT.darkened(0.12));
    // The top lamp sits on the edge of the hood.
    b.block_at(moved(wall, 0.0, 3.38, -0.06), vec3(0.32, 0.26, 0.18), DARK);
    add_lamp(b, end_wall(end, HOOD_END + 0.03), end, 0.0, 3.38, 0.10, false);
    for side in [-1.0, 1.0] {
        add_lamp(b, wall, end, side * 0.78, 2.26, 0.11, false);
        add_lamp(b, wall, end, side * 0.78, 1.97, 0.11, true);
        add_rail(
            b,
            RAIL,
            &[wall.transform_point3(vec3(side * 0.42, 1.7, 0.05)), wall.transform_point3(vec3(side * 0.42, 2.7, 0.05))],
        );
    }
    b.cylinder(
        at(0.28, HOOD_TOP, end * 5.75),
        at(0.28, HOOD_TOP + 0.16, end * 5.75),
        0.06,
        10,
        Color::srgb_u8(0xe0, 0x7b, 0x1c),
    );
    add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, 1.045, None);
    b.block(at(0.0, 1.48, end * (HALF_FRAME + 0.015)), vec3(0.80, 0.19, 0.03), PLATE);
    for side in [-1.0, 1.0] {
        let blade = |right: f32, up: f32, forward: f32| at(side * right, up, end * forward);
        b.face(
            [blade(0.0, 0.82, 6.10), blade(1.45, 0.82, 6.0), blade(1.30, 0.20, 6.12), blade(0.0, 0.20, 6.26)],
            at(0.0, 0.0, end),
            DARK,
        );
        b.face(
            [blade(0.0, 0.82, 6.09), blade(1.45, 0.82, 5.99), blade(1.30, 0.20, 6.11), blade(0.0, 0.20, 6.25)],
            at(0.0, 0.0, -end),
            DARK,
        );
        b.face(
            [blade(0.0, 0.26, 6.262), blade(1.31, 0.26, 6.122), blade(1.30, 0.20, 6.135), blade(0.0, 0.20, 6.275)],
            at(0.0, 0.0, end),
            YELLOW,
        );
    }
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.88);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, cab_width(WAIST));
        let turn = aside(side);
        let middle = side * (CAB_FRONT + CAB_BACK) / 2.0;
        cargo_logo(
            b,
            facing(wall.transform_point3(vec3(middle - 0.58, 2.62, 0.012)), turn),
            0.56,
            WHITE,
            LIGHT.lightened(0.15),
        );
        b.write(
            facing(wall.transform_point3(vec3(middle - 0.20, 2.62, 0.012)), turn),
            "Cargo",
            0.40,
            LIGHT.lightened(0.15),
            NARROW.left(),
        );
        b.write(
            facing(wall.transform_point3(vec3(middle, 1.80, 0.012)), turn),
            "CZ-ČDC 92 54 2 742 791-7",
            0.12,
            WHITE,
            NARROW,
        );
    }
    for end in [-1.0, 1.0] {
        b.write(facing(at(0.0, 1.48, end * (HALF_FRAME + 0.035)), ahead(end)), "742 791-7", 0.155, WHITE, NARROW);
    }
}
