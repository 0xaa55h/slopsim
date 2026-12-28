//! The colours of the liveries, and what is written on them.

use super::shell::{GROOVE, SHELL};
use super::{FRAME_TOP, FRONT_SIDE, ROOF_TOP, ROOM_END, WALL, WALL_TOP};
use crate::lettering::Style;
use crate::model_builder::{ModelBuilder, end_wall, moved, side_wall};
use crate::vehicles::cab_shell::edge_at;
use crate::vehicles::electric_parts::{FRAME, RED, YELLOW};
use crate::vehicles::{REGIO_JET_YELLOW, cargo_logo, regio_jet_logo};
use bevy::color::Color;
use glam::Affine3A;
use sim::math::lerp;

const WHITE: Color = Color::srgb_u8(0xe4, 0xe6, 0xe9);
const CARGO_LIGHT: Color = Color::srgb_u8(0x36, 0x70, 0xd2);
const CARGO_DARK: Color = Color::srgb_u8(0x26, 0x30, 0x60);
/// Slanted stripes from the middle to the cab: where each begins and ends under the roof, and over the frame.
const STRIPES: [[f32; 4]; 5] = [
    [2.52, 2.59, 3.78, 3.87],
    [3.08, 3.28, 4.32, 4.52],
    [3.72, 3.98, 4.87, 5.15],
    [4.30, 4.87, 5.42, 5.95],
    [5.02, 5.68, 6.15, 6.72],
];
/// Under the window of the cab.
const WINDOW_BOTTOM: f32 = 2.61;

pub enum Livery {
    /// Blue with slanted stripes and white cabs, as on 388 001.
    Cargo,
    /// Yellow with white around the front, as on 388 204.
    RegioJet,
}

pub struct Paint {
    pub wall: Color,
    /// The sides of the roof over the cab, and its top.
    pub cab_roof: Color,
    pub cab_top: Color,
    pub front: Color,
    /// Along the bottom of the front, and how high that is.
    pub front_edge: (Color, f32),
    /// Around the windscreen.
    pub hood: Color,
    pub frame: Color,
    pub roof: Color,
    pub pantograph: Color,
    pub insulator: Color,
    pub plough: Color,
    /// Painted over the shell for a side of the locomotive.
    pub bands: fn(&mut ModelBuilder, f32),
    pub lettering: fn(&mut ModelBuilder),
}

impl Livery {
    pub fn paint(&self) -> Paint {
        match self {
            Self::Cargo => Paint {
                wall: WHITE,
                cab_roof: WHITE,
                cab_top: WHITE,
                front: CARGO_DARK,
                front_edge: (WHITE, 0.10),
                hood: Color::srgb(0.27, 0.28, 0.29),
                frame: Color::srgb_u8(0x5c, 0x5f, 0x62),
                roof: Color::srgb_u8(0x47, 0x4e, 0x50),
                pantograph: Color::srgb(0.22, 0.22, 0.23),
                insulator: Color::srgb(0.40, 0.17, 0.12),
                plough: FRAME,
                bands: add_cargo_stripes,
                lettering: add_cargo_lettering,
            },
            Self::RegioJet => Paint {
                wall: REGIO_JET_YELLOW,
                cab_roof: WHITE,
                cab_top: REGIO_JET_YELLOW,
                front: REGIO_JET_YELLOW,
                front_edge: (RED, 0.05),
                hood: Color::srgb(0.22, 0.24, 0.26),
                frame: Color::srgb_u8(0x2c, 0x38, 0x42),
                roof: Color::srgb_u8(0x4e, 0x62, 0x6e),
                pantograph: Color::srgb(0.60, 0.62, 0.64),
                insulator: Color::srgb(0.55, 0.13, 0.10),
                plough: YELLOW,
                bands: add_white_front,
                lettering: add_regio_jet_lettering,
            },
        }
    }
}

/// Where the front begins, as a place around the body.
fn front_at(height: f32) -> f32 {
    SHELL.place_across(height, FRONT_SIDE)
}

fn add_cargo_stripes(b: &mut ModelBuilder, side: f32) {
    let paint = 0.004;
    let slope = |[top, bottom]: [f32; 2], height: f32| lerp(bottom, top, (height - 1.38) / (3.32 - 1.38));
    // The dark front begins at a slanted line under the window, and at another over the door. It also lies under
    // the windscreen, so that no white shows beside it.
    let dark_from = |height: f32| 7.62 + (2.60 - height) * 0.71;
    for end in [-1.0, 1.0] {
        let ends = (side, end);
        let room = (FRAME_TOP, WALL_TOP);
        SHELL.fill(b, ends, room, |h| (0.0, slope([5.78, 6.82], h)), CARGO_LIGHT, paint, 1.0);
        for [top_from, top_to, from, to] in STRIPES {
            let range = |h: f32| (slope([top_from, from], h), slope([top_to, to], h));
            SHELL.fill(b, ends, room, range, CARGO_DARK, 2.0 * paint, 1.0);
        }
        let below = (FRAME_TOP, WINDOW_BOTTOM);
        let along = |h: f32| SHELL.place_along(h, dark_from(h));
        SHELL.fill(b, ends, below, |h| (along(h), SHELL.middle()), CARGO_DARK, paint, 0.03);
        SHELL.fill(b, ends, below, |h| (SHELL.place_along(h, dark_from(h) - 0.07), along(h)), CARGO_LIGHT, paint, 0.03);
        SHELL.fill(b, ends, (WINDOW_BOTTOM, WALL_TOP), |_| (7.23, SHELL.middle()), CARGO_DARK, paint, 0.03);
        let over_door = |h: f32| (SHELL.place_along(h, 7.15 - (h - WALL_TOP) * 0.4), SHELL.middle());
        SHELL.fill(b, ends, (WALL_TOP - 0.02, ROOF_TOP), over_door, CARGO_DARK, 0.012, 0.03);
        let groove = |h: f32, by: f32| SHELL.place_along(h, edge_at(&GROOVE, h) + by);
        SHELL.fill(b, ends, (FRAME_TOP, 3.20), |h| (groove(h, -0.035), groove(h, 0.035)), WHITE, 2.0 * paint, 0.02);
    }
}

fn add_white_front(b: &mut ModelBuilder, side: f32) {
    for end in [-1.0, 1.0] {
        let range = |h: f32| (SHELL.place_along(h, edge_at(&GROOVE, h)), front_at(h));
        SHELL.fill(b, (side, end), (1.50, WALL_TOP), range, WHITE, 0.004, 0.02);
    }
}

fn on_wall(side: f32, x: f32, y: f32) -> Affine3A {
    moved(side_wall(side, WALL), x, y, 0.015)
}

/// So far to the right of someone looking at the end.
fn on_front(end: f32, right: f32, height: f32) -> Affine3A {
    moved(end_wall(end, SHELL.level_at(height).length + 0.02), right, height, 0.0)
}

fn add_cargo_lettering(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        cargo_logo(b, on_wall(side, -0.92, 2.32), 1.05, CARGO_DARK, WHITE);
        b.write(on_wall(side, -0.25, 2.32), "Cargo", 0.62, WHITE, Style::narrow(1.0).left());
        add_numbers(b, side, "91 54 7 388 001-0 CZ-ČDC");
    }
    for end in [-1.0, 1.0] {
        cargo_logo(b, on_front(end, 0.0, 1.94), 0.32, WHITE, CARGO_LIGHT);
        b.write(on_front(end, 0.0, 1.68), "388 001-0", 0.17, WHITE, Style::narrow(0.92));
    }
}

fn add_regio_jet_lettering(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        regio_jet_logo(b, on_wall(side, -1.45, 2.71), 1.19);
        add_numbers(b, side, "91 54 7 388 204-0 CZ-RJ");
    }
    for end in [-1.0, 1.0] {
        regio_jet_logo(b, on_front(end, 0.24, 1.94), 0.22);
        b.write(on_front(end, 0.0, 1.68), "388 204-0", 0.15, FRAME, Style::narrow(0.92));
    }
}

fn add_numbers(b: &mut ModelBuilder, side: f32, number: &str) {
    b.write(on_wall(side, -0.87, 1.24), number, 0.16, WHITE, Style::narrow(0.92).left());
    // That of the cab, beside its door.
    for end in [-1.0, 1.0] {
        let cab = if end > 0.0 { "1" } else { "2" };
        b.write(on_wall(side, side * end * 7.42, 1.29), cab, 0.17, WHITE, Style::narrow(0.92));
        b.write(on_wall(side, side * end * (ROOM_END - 0.45), 1.24), "160", 0.13, WHITE, Style::narrow(0.92));
    }
}
