//! Railcar of class 810 (Vagonka Studénka M 152.0) and its trailer 010, both on two axles. From the maker's
//! drawings: 13.97 m over buffers, body 13.103 m, axles 8 m apart, buffers 1.06 m high, windows 1.316 m wide
//! and 164 mm apart. The rest is measured on these drawings, the livery on a photograph of 810 477-0. The
//! trailer has no apron and is painted like the railcar.

use crate::lettering::{Picture, Style};
use crate::model_builder::{ModelBuilder, at, end_wall, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, ahead, aside};
use bevy::color::Color;
use glam::{vec2, vec3};

use super::railcar_shell::{AXLE, Apron, RailcarShell, Window, add_window};
use super::shunter_parts::{add_end_gear, add_lamp, add_rail};

const LENGTH: f32 = 13.97;
const WALL_BOTTOM: f32 = 0.94;
const DOOR_BOTTOM: f32 = 0.75;
const DOOR_FROM: f32 = 4.40;
const DOOR_TO: f32 = 5.55;
const CREAM_FROM: f32 = 1.32;
const CREAM_TO: f32 = 1.89;
const WINDOW_BOTTOM: f32 = 2.01;
const WINDOW_TOP: f32 = 2.85;
const WINDOW_BAR: f32 = 2.45;
const SHELL: RailcarShell = RailcarShell {
    arch: &[vec2(1.50, 3.04), vec2(1.46, 3.15), vec2(1.32, 3.25), vec2(1.05, 3.33), vec2(0.60, 3.40), vec2(0.0, 3.43)],
    plan: &[vec2(0.0, 0.0), vec2(0.50, 0.01), vec2(0.95, 0.05), vec2(1.28, 0.12), vec2(1.42, 0.20), vec2(1.50, 0.34)],
    nose: &[vec2(0.34, 6.44), vec2(0.80, 6.54), vec2(1.95, 6.55), vec2(3.04, 6.37), vec2(3.43, 6.49)],
};
const RED: Color = Color::srgb_u8(0x92, 0x22, 0x30);
const CREAM: Color = Color::srgb_u8(0xdc, 0xd9, 0xb4);
const ROOF: Color = Color::srgb_u8(0xb4, 0xb9, 0xaa);
const YELLOW: Color = Color::srgb_u8(0xdc, 0xcb, 0x38);
const ALUMINIUM: Color = Color::srgb(0.76, 0.77, 0.76);
const DARK: Color = Color::srgb(0.14, 0.14, 0.15);
const UNDER: Color = Color::srgb(0.22, 0.22, 0.22);
const GLASS: Color = Color::srgb(0.17, 0.21, 0.22);
const PLATE: Color = Color::srgb_u8(0xc5, 0x40, 0x2f);
const WHITE: Color = Color::srgb(0.92, 0.92, 0.90);
const BLACK: Color = Color::srgb(0.10, 0.10, 0.11);

/// Half width and half length of the body at a height, where the driver sits.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    (SHELL.half_width(), SHELL.reach_at(0.6, height))
}

pub fn build(is_trailer: bool) -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b, is_trailer);
        add_text(b, is_trailer);
    });
    VehicleModel { body, bogie: &AXLE, pantograph: None, load: None }
}

fn build_body(b: &mut ModelBuilder, is_trailer: bool) {
    SHELL.add_roof(b, &SHELL, (-9.0, 9.0), |_| ROOF);
    for side in [-1.0, 1.0] {
        add_side(b, side, is_trailer);
    }
    for end in [-1.0, 1.0] {
        add_end(b, end, is_trailer);
    }
    add_underframe(b, is_trailer);
    // Ventilators.
    for along in [-0.25, 3.0, -3.4] {
        b.cylinder(at(0.0, 3.40, along), at(0.0, 3.47, along), 0.16, 14, ROOF.darkened(0.2));
        b.cylinder(at(0.0, 3.47, along), at(0.0, 3.50, along), 0.26, 14, ROOF.darkened(0.1));
    }
    if !is_trailer {
        for side in [-1.0, 1.0] {
            b.cylinder(
                at(side * 0.55, 3.38, 4.9),
                at(side * 0.55, 3.72, 4.9),
                0.035,
                8,
                Color::srgb_u8(0x3f, 0x82, 0xb5),
            );
        }
    }
}

fn add_side(b: &mut ModelBuilder, side: f32, is_trailer: bool) {
    let half = SHELL.half_width();
    let way = at(side, 0.0, 0.0);
    // The second bottom is the one at the far edge.
    let wall = |b: &mut ModelBuilder, (from, to): (f32, f32), [bottom, bottom_to, top]: [f32; 3], color: Color| {
        let point = |height, along| at(side * half, height, along);
        b.face([point(bottom, from), point(bottom_to, to), point(top, to), point(top, from)], way, color);
    };
    wall(b, (-DOOR_FROM, DOOR_FROM), [WALL_BOTTOM, WALL_BOTTOM, CREAM_FROM], RED);
    wall(b, (-DOOR_FROM, DOOR_FROM), [CREAM_FROM, CREAM_FROM, CREAM_TO], CREAM);
    wall(b, (-DOOR_FROM, DOOR_FROM), [CREAM_TO, CREAM_TO, SHELL.eave()], RED);
    for end in [-1.0, 1.0] {
        // Lower at the door, with a slope before it.
        wall(b, (end * (DOOR_FROM - 0.22), end * DOOR_FROM), [WALL_BOTTOM, DOOR_BOTTOM, WALL_BOTTOM + 0.01], RED);
        wall(b, (end * DOOR_FROM, end * DOOR_TO), [DOOR_BOTTOM, DOOR_BOTTOM, SHELL.eave()], RED);
        if is_trailer {
            wall(b, (end * DOOR_TO, end * 5.80), [DOOR_BOTTOM, WALL_BOTTOM - 0.02, WALL_BOTTOM], RED);
            SHELL.add_corner(b, (side, end), DOOR_TO, (WALL_BOTTOM - 0.02, CREAM_FROM), RED);
        } else {
            SHELL.add_corner(b, (side, end), DOOR_TO, (DOOR_BOTTOM, CREAM_FROM), RED);
        }
        SHELL.add_corner(b, (side, end), DOOR_TO, (CREAM_FROM, CREAM_TO), CREAM);
        SHELL.add_corner(b, (side, end), DOOR_TO, (CREAM_TO, SHELL.eave()), RED);
    }
    let wall = side_wall(side, half);
    let patch = |b: &mut ModelBuilder, along: f32, height: f32, width: f32, tall: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, side * along, height, proud / 2.0), vec3(width, tall, proud), color)
    };
    for i in 0..6 {
        add_window(
            b,
            wall,
            Window {
                x: side * (i as f32 - 2.5) * 1.48,
                bottom: WINDOW_BOTTOM,
                top: WINDOW_TOP,
                width: 1.316,
                frame: ALUMINIUM,
                bar: Some(WINDOW_BAR),
                radius: 0.08,
            },
        );
    }
    // A strip where the wall meets the frame, and the gutter.
    patch(b, 0.0, 1.05, 2.0 * DOOR_FROM, 0.012, 0.012, RED.darkened(0.35));
    b.block(at(side * (half + 0.01), SHELL.eave(), 0.0), vec3(0.03, 0.03, 12.1), RED.darkened(0.2));
    for end in [-1.0, 1.0] {
        for spot in [4.60, 5.50] {
            patch(
                b,
                end * spot,
                (DOOR_BOTTOM + SHELL.eave()) / 2.0,
                0.02,
                SHELL.eave() - DOOR_BOTTOM - 0.04,
                0.012,
                RED.darkened(0.5),
            );
        }
        patch(b, end * 5.05, 2.97, 0.90, 0.02, 0.012, RED.darkened(0.5));
        for (spot, bottom, top, width) in [(5.05, WINDOW_BOTTOM, 2.80, 0.48), (5.80, 2.03, 2.97, 0.45)] {
            let x = side * end * spot;
            add_window(b, wall, Window { x, bottom, top, width, frame: DARK, bar: None, radius: 0.10 });
        }
        // Handle in the door, and the rail beside it.
        patch(b, end * 5.33, 1.32, 0.07, 0.34, 0.03, ALUMINIUM);
        b.bar(
            wall.transform_point3(vec3(side * end * 5.62, 1.15, 0.06)),
            wall.transform_point3(vec3(side * end * 5.62, 1.93, 0.06)),
            0.03,
            ALUMINIUM,
        );
        // Signs for the class.
        patch(b, end * 4.86, 1.46, 0.14, 0.16, 0.008, WHITE);
        // Steps with yellow edges.
        for (height, reach) in [(0.50, 0.04), (0.27, 0.10)] {
            b.block(at(side * (1.34 + reach / 2.0), height, end * 5.08), vec3(0.24 + reach, 0.035, 1.05), UNDER);
            b.block(
                at(side * (1.47 + reach), height, end * 5.08),
                vec3(0.02, 0.05, 1.05),
                if height > 0.4 { YELLOW } else { UNDER },
            );
        }
        for spot in [4.60, 5.55] {
            b.bar(at(side * 1.34, 0.27, end * spot), at(side * 1.34, 0.80, end * spot), 0.035, UNDER);
        }
        if !is_trailer {
            // Mirror.
            let mirror = 6.02;
            b.bar(at(side * 1.50, 2.62, end * (mirror - 0.08)), at(side * 1.70, 2.62, end * mirror), 0.025, DARK);
            b.bar(at(side * 1.50, 2.15, end * (mirror - 0.08)), at(side * 1.70, 2.15, end * mirror), 0.025, DARK);
            b.block(at(side * 1.70, 2.38, end * mirror), vec3(0.17, 0.40, 0.09), DARK);
        }
    }
    // Number and the board with the destination.
    patch(b, -0.08, 1.43, 0.86, 0.21, 0.015, PLATE);
    patch(b, -2.20, 1.70, 0.44, 0.30, 0.03, ALUMINIUM);
    patch(b, -2.20, 1.72, 0.38, 0.17, 0.036, WHITE);
}

fn add_end(b: &mut ModelBuilder, end: f32, is_trailer: bool) {
    let half = SHELL.half_width();
    let bottom = if is_trailer { WALL_BOTTOM - 0.02 } else { 0.80 };
    let panel = |b: &mut ModelBuilder, edges: (f32, f32), heights: (f32, f32), proud: f32, color: Color| {
        SHELL.add_end_panel(b, end, |_| edges, heights, proud, color);
    };
    panel(b, (-half, half), (bottom, CREAM_FROM), 0.0, RED);
    panel(b, (-half, half), (CREAM_FROM, CREAM_TO), 0.0, CREAM);
    panel(b, (-half, half), (CREAM_TO, SHELL.eave()), 0.0, RED);
    SHELL.add_gable(b, end, RED);
    if !is_trailer {
        let edge = Some((0.10, YELLOW));
        SHELL.add_apron(b, end, Apron { top: 0.80, bottom: 0.34, narrow: 1.04, behind: DOOR_TO, color: RED, edge });
    }
    // A strip under the roof, which the gable leans out of.
    panel(b, (-half, half), (3.01, 3.05), 0.015, RED.darkened(0.12));
    for side in [-1.0, 1.0] {
        // Two windscreens.
        let pane = |from: f32, to: f32| if side < 0.0 { (-to, -from) } else { (from, to) };
        let (outer, inner) = (pane(0.05, 1.36), pane(0.09, 1.32));
        panel(b, outer, (2.00, 2.97), 0.006, DARK);
        panel(b, inner, (2.04, 2.93), 0.012, GLASS);
        // Wipers hang from above, to the side of what the driver looks at.
        let foot = SHELL.end_at(end, side * 0.42, 2.97).transform_point3(vec3(side * 0.42, 2.97, 0.04));
        let tip = SHELL.end_at(end, side * 0.17, 2.50).transform_point3(vec3(side * 0.17, 2.50, 0.04));
        b.bar(foot, tip, 0.02, BLACK);
        b.bar(tip + vec3(0.0, 0.20, 0.0), tip - vec3(0.0, 0.20, 0.0), 0.018, BLACK);
        // A box with a white lamp inside and a red one outside.
        let reach = SHELL.reach_at(1.0, 1.62);
        b.block(at(side * 0.99, 1.62, end * (reach - 0.03)), vec3(0.66, 0.30, 0.22), CREAM);
        let front = end_wall(end, reach + 0.08);
        add_lamp(b, front, end, side * 0.83, 1.63, 0.115, false);
        add_lamp(b, front, end, side * 1.14, 1.63, 0.115, true);
        // Foothold under the buffer.
        let frame = SHELL.end_at(end, side * 0.875, 0.80);
        add_rail(
            b,
            if is_trailer { UNDER } else { RED.lightened(0.1) },
            &[
                frame.transform_point3(vec3(side * 0.60, 0.92, 0.03)),
                frame.transform_point3(vec3(side * 0.60, 0.74, 0.16)),
                frame.transform_point3(vec3(side * 1.12, 0.74, 0.16)),
                frame.transform_point3(vec3(side * 1.18, 0.92, 0.03)),
            ],
        );
    }
    // The oval glass of the upper lamps.
    let gable = SHELL.end_at(end, 0.0, 3.22);
    b.slab_at(gable, &rounded_rect(0.115, vec2(0.0, 3.22), vec2(0.44, 0.25)), -0.04, 0.03, DARK, true);
    for side in [-1.0, 1.0] {
        add_lamp(b, gable, end, side * 0.10, 3.22, 0.085, false);
    }
    add_end_gear(b, end, 6.53, LENGTH / 2.0, 1.06, None);
    if is_trailer {
        b.block(at(0.0, 0.86, end * 6.40), vec3(2.5, 0.16, 0.20), UNDER);
    }
}

fn add_underframe(b: &mut ModelBuilder, is_trailer: bool) {
    // Closes the body from below.
    b.block(at(0.0, WALL_BOTTOM + 0.02, 0.0), vec3(2.92, 0.05, 12.1), UNDER);
    b.block(at(0.0, 0.82, 0.0), vec3(1.0, 0.18, 12.4), UNDER);
    if is_trailer {
        b.block(at(0.0, 0.63, 0.0), vec3(2.5, 0.50, 2.52), UNDER.lightened(0.05));
        for side in [-1.0, 1.0] {
            for spot in [-0.63, 0.63] {
                b.block(at(side * 1.255, 0.63, spot), vec3(0.02, 0.40, 1.16), UNDER.lightened(0.12));
            }
        }
        return;
    }
    // The engine lies between the axles, behind a red cover on both sides.
    b.block(at(0.0, 0.62, 0.2), vec3(2.5, 0.46, 3.2), DARK);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, 1.45);
        let x = |along: f32| side * along;
        b.slab_at(
            wall,
            &[vec2(x(2.10), 0.96), vec2(x(-1.75), 0.96), vec2(x(-1.60), 0.42), vec2(x(1.92), 0.42)],
            -0.10,
            0.0,
            RED.darkened(0.06),
            true,
        );
        b.tipped_cylinder(
            wall.transform_point3(vec3(x(1.60), 0.70, -0.02)),
            wall.transform_point3(vec3(x(1.60), 0.70, 0.015)),
            0.15,
            16,
            ALUMINIUM.darkened(0.4),
            DARK,
            false,
        );
        for spot in [-1.4, 0.1, 1.2] {
            b.block_at(moved(wall, x(spot), 0.52, 0.01), vec3(0.05, 0.05, 0.03), DARK);
        }
        b.block(at(side * 1.15, 0.62, 2.72), vec3(0.45, 0.34, 0.60), Color::srgb(0.42, 0.41, 0.37));
        b.block(at(side * 1.10, 0.66, -2.45), vec3(0.50, 0.46, 0.85), UNDER.lightened(0.08));
    }
    b.cylinder(at(0.1, 0.55, -1.4), at(0.1, 0.45, -3.8), 0.06, 8, DARK);
}

fn add_text(b: &mut ModelBuilder, is_trailer: bool) {
    const NARROW: Style = Style::narrow(0.80);
    let number = if is_trailer { "010 123-8" } else { "810 477-0" };
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, SHELL.half_width());
        let turn = aside(side);
        b.picture(
            facing(wall.transform_point3(vec3(side * 2.95, 1.61, 0.012)), turn),
            Picture::CeskeDrahy,
            0.46,
            BLACK,
        );
        b.write(facing(wall.transform_point3(vec3(side * -0.08, 1.43, 0.025)), turn), number, 0.16, WHITE, NARROW);
        b.write(
            facing(wall.transform_point3(vec3(side * -1.2, 1.14, 0.012)), turn),
            if is_trailer { "Btax⁷⁸⁰" } else { "CZ-ČD 95 54 5 810 477-0" },
            0.075,
            WHITE,
            NARROW,
        );
        for end in [-1.0, 1.0] {
            b.write(
                facing(wall.transform_point3(vec3(side * end * 4.86, 1.72, 0.012)), turn),
                "2",
                0.26,
                WHITE,
                NARROW,
            );
        }
    }
    for end in [-1.0, 1.0] {
        b.picture(
            facing(SHELL.end_at(end, 0.0, 1.63).transform_point3(vec3(0.0, 1.63, 0.015)), ahead(end)),
            Picture::CeskeDrahy,
            0.34,
            BLACK,
        );
        b.write(
            facing(SHELL.end_at(end, 0.95, 1.39).transform_point3(vec3(-0.95, 1.395, 0.025)), ahead(end)),
            number,
            0.12,
            BLACK,
            NARROW,
        );
    }
}
