//! The colours of the liveries, and what is written on them.

use crate::lettering::{Picture, Style};
use crate::model_builder::{ModelBuilder, end_wall, moved, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Affine3A, Vec2, vec2};

use super::shell::SHELL;
use super::{CAB_SEAM, FRAME_TOP, LAMP_SIDE, MASK_TOP, RAIL, ROOM_END, STEEL, WALL, WALL_TOP, WHITE};
use crate::vehicles::cab_shell::edge_at;
use crate::vehicles::cargo_logo;

/// White lines run between the blue stripes: the lower edge of the topmost, their spacing and height.
const FIRST_LINE: f32 = 2.955;
const LINE_PITCH: f32 = 0.1415;
const LINE_HEIGHT: f32 = 0.047;
/// Where the blue stripes begin, from the middle to the right of someone looking at the side, from the
/// topmost down. Each begins further left at its lower edge.
const STRIPE_TIPS: [f32; 12] = [0.93, 1.21, -0.32, 1.40, -0.08, 0.48, -1.68, -0.04, -0.76, 0.18, -1.23, -0.29];
/// Where the white lines end on the cab.
const LINE_ENDS: [f32; 11] = [8.35, 8.45, 8.54, 8.61, 8.68, 8.77, 8.87, 8.86, 8.84, 8.82, 8.80];
/// The edge between blue and the white around the windscreen, as (metres from the middle, height).
const BLUE_TOP: [Vec2; 10] = [
    vec2(CAB_SEAM, 3.36),
    vec2(8.30, 3.33),
    vec2(8.45, 3.25),
    vec2(8.55, 3.14),
    vec2(8.65, 3.00),
    vec2(8.75, 2.84),
    vec2(8.85, 2.69),
    vec2(8.95, 2.53),
    vec2(9.04, 2.39),
    vec2(9.08, MASK_TOP),
];
/// Under the blue band on the white end.
const BLUE_BOTTOM: [Vec2; 10] = [
    vec2(CAB_SEAM, 3.04),
    vec2(8.20, 3.03),
    vec2(8.30, 2.97),
    vec2(8.40, 2.87),
    vec2(8.50, 2.73),
    vec2(8.60, 2.55),
    vec2(8.70, 2.36),
    vec2(8.80, 2.22),
    vec2(8.90, 2.10),
    vec2(8.94, 2.06),
];
/// The same edges on 193 294, whose bands come down to the lamp: the top of the white one and of the light blue one.
const CITY_WHITE_TOP: [Vec2; 12] = [
    vec2(7.35, 3.125),
    vec2(7.62, 3.115),
    vec2(7.82, 3.085),
    vec2(7.98, 3.00),
    vec2(CAB_SEAM, 2.86),
    vec2(8.21, 2.73),
    vec2(8.32, 2.56),
    vec2(8.44, 2.41),
    vec2(8.555, 2.29),
    vec2(8.67, 2.19),
    vec2(8.76, 2.13),
    vec2(8.90, 2.08),
];
const CITY_BLUE_TOP: [Vec2; 11] = [
    vec2(7.30, 2.43),
    vec2(7.52, 2.42),
    vec2(7.69, 2.39),
    vec2(7.95, 2.315),
    vec2(CAB_SEAM, 2.18),
    vec2(8.21, 2.085),
    vec2(8.32, 1.925),
    vec2(8.44, 1.78),
    vec2(8.555, 1.685),
    vec2(8.67, 1.605),
    vec2(8.82, 1.55),
];
const CITY_DARK: Color = Color::srgb_u8(0x2b, 0x3a, 0x66);
const CITY_LIGHT: Color = Color::srgb_u8(0x3f, 0x86, 0xc8);
const CITY_WHITE: Color = Color::srgb_u8(0xdb, 0xe1, 0xe2);
const CITY_SIGN: Color = Color::srgb_u8(0x1a, 0x9a, 0xe3);
const CARGO_LIGHT: Color = Color::srgb_u8(0x14, 0x9c, 0xe6);
const CARGO_DARK: Color = Color::srgb_u8(0x25, 0x51, 0xa6);
/// Where the light blue of ČD Cargo ends.
const CARGO_LIGHT_TOP: f32 = 2.46;
const DB_RED: Color = Color::srgb_u8(0xd0, 0x26, 0x0d);
const BLUE: Color = Color::srgb_u8(0x2a, 0x3f, 0x7d);

pub enum Livery {
    /// White with blue stripes and a big logo, as on 384 004.
    CeskeDrahy,
    /// Dark blue, white and light blue with the skylines of four cities, as on 193 294.
    Cities,
    /// All red, as on 5 170 021 of DB Schenker Rail Polska.
    DbSchenker,
    /// Two blues with a map of Europe, as on 383 001.
    Cargo,
}

/// Where two colours are given, the first is for the half of the side with the stripes.
pub struct Paint {
    pub shell: Color,
    pub mask: Color,
    pub gap: [Color; 2],
    pub room_edge: [Color; 2],
    pub door_rail: [Color; 2],
    pub windscreen_rail: Color,
    /// What the bottom of the cab has over the frame, if anything.
    pub skirt: Option<Color>,
    /// Painted over the shell for a side of the locomotive.
    pub bands: fn(&mut ModelBuilder, f32),
    pub lettering: fn(&mut ModelBuilder),
}

impl Livery {
    pub fn paint(&self) -> Paint {
        match self {
            Self::CeskeDrahy => Paint {
                shell: WHITE,
                mask: BLUE,
                gap: [BLUE.darkened(0.5), WHITE.darkened(0.35)],
                room_edge: [WHITE, WHITE.darkened(0.2)],
                door_rail: [STEEL.darkened(0.35), STEEL],
                windscreen_rail: WHITE.darkened(0.05),
                skirt: None,
                bands: add_stripes,
                lettering: add_striped_lettering,
            },
            Self::Cities => Paint {
                shell: CITY_DARK,
                mask: CITY_DARK,
                gap: [CITY_DARK.darkened(0.3); 2],
                room_edge: [CITY_WHITE.darkened(0.2); 2],
                door_rail: [RAIL; 2],
                windscreen_rail: CITY_DARK.lightened(0.08),
                skirt: Some(CITY_LIGHT),
                bands: add_city_bands,
                lettering: add_city_lettering,
            },
            Self::DbSchenker => Paint {
                shell: DB_RED,
                mask: DB_RED,
                gap: [DB_RED.darkened(0.5); 2],
                room_edge: [DB_RED.darkened(0.12); 2],
                door_rail: [RAIL; 2],
                windscreen_rail: RAIL,
                skirt: Some(DB_RED),
                bands: |_, _| {},
                lettering: add_db_lettering,
            },
            Self::Cargo => Paint {
                shell: CARGO_DARK,
                mask: CARGO_LIGHT,
                gap: [CARGO_DARK.darkened(0.4); 2],
                room_edge: [CARGO_DARK.darkened(0.2); 2],
                door_rail: [RAIL; 2],
                windscreen_rail: STEEL,
                skirt: Some(CARGO_LIGHT),
                bands: add_cargo_band,
                lettering: add_cargo_lettering,
            },
        }
    }
}

fn add_stripes(b: &mut ModelBuilder, side: f32) {
    let paint = 0.004;
    // Seen from beside it the stripes always run to the right: to the front on the right side, to the rear on the left one.
    let striped = side;
    let white = -side;
    // Blue over the whole length under the roof, sweeping down to the mask on both ends.
    SHELL.fill(
        b,
        (side, striped),
        (FIRST_LINE, WALL_TOP),
        |h| (0.0, SHELL.place_along(h, edge_at(&BLUE_TOP, h))),
        BLUE,
        paint,
        0.02,
    );
    SHELL.fill(
        b,
        (side, white),
        (3.04, WALL_TOP),
        |h| (0.0, SHELL.place_along(h, edge_at(&BLUE_TOP, h))),
        BLUE,
        paint,
        0.02,
    );
    for end in [striped, white] {
        SHELL.fill(
            b,
            (side, end),
            (WALL_TOP, BLUE_TOP[0].y),
            |h| (ROOM_END, SHELL.place_along(h, edge_at(&BLUE_TOP, h))),
            BLUE,
            paint,
            0.02,
        );
    }
    SHELL.fill(
        b,
        (side, white),
        (MASK_TOP, 3.04),
        |h| (SHELL.place_along(h, edge_at(&BLUE_BOTTOM, h)), SHELL.place_along(h, edge_at(&BLUE_TOP, h))),
        BLUE,
        paint,
        0.02,
    );
    SHELL.fill(
        b,
        (side, white),
        (2.06, MASK_TOP),
        |h| (SHELL.place_along(h, edge_at(&BLUE_BOTTOM, h)), SHELL.place_across(h, LAMP_SIDE)),
        BLUE,
        paint,
        0.02,
    );
    // The space the topmost stripe leaves white under the band.
    SHELL.fill(
        b,
        (side, striped),
        (FIRST_LINE, 3.04),
        |h| (0.0, STRIPE_TIPS[0] + (h - FIRST_LINE) * 1.6),
        WHITE,
        2.0 * paint,
        0.02,
    );
    let end_of_blue = |height: f32| {
        if height >= MASK_TOP {
            SHELL.place_along(height, edge_at(&BLUE_TOP, height))
        } else {
            SHELL.place_across(height, LAMP_SIDE)
        }
    };
    let stripe = |b: &mut ModelBuilder, bottom: f32, top: f32, tip: f32| {
        let from = |height: f32| tip + (height - bottom) * 1.6;
        // Finer where the slanted tip lies across the middle, which is painted from both sides.
        let step = if f32::abs(tip) < 0.16 { 0.006 } else { 0.02 };
        SHELL.fill(b, (side, striped), (bottom, top), |h| (f32::max(0.0, from(h)), end_of_blue(h)), BLUE, paint, step);
        if tip < 0.0 {
            SHELL.fill(b, (side, white), (bottom, top), |h| (0.0, f32::max(0.0, -from(h))), BLUE, paint, step);
        }
    };
    for (i, end) in LINE_ENDS.into_iter().enumerate() {
        let line = FIRST_LINE - i as f32 * LINE_PITCH;
        let slant = if i < 6 { 0.8 } else { 0.0 };
        // Beyond the end of the line the cab is all blue; a little higher than the line, to leave no crack.
        SHELL.fill(
            b,
            (side, striped),
            (line - LINE_HEIGHT - 0.003, line + 0.003),
            |h| (SHELL.place_along(h, end - (h - line) * slant), end_of_blue(h)),
            BLUE,
            paint,
            0.006,
        );
        let bottom = line - LINE_PITCH;
        stripe(b, f32::max(bottom, FRAME_TOP + 0.03), line - LINE_HEIGHT, STRIPE_TIPS[i + 1]);
    }
}

fn add_city_bands(b: &mut ModelBuilder, side: f32) {
    let paint = 0.004;
    let step = 0.01;
    let white_top = CITY_WHITE_TOP[0].y;
    let white_end = CITY_WHITE_TOP[CITY_WHITE_TOP.len() - 1].y;
    let blue_top = CITY_BLUE_TOP[0].y;
    let blue_end = CITY_BLUE_TOP[CITY_BLUE_TOP.len() - 1].y;
    let edge = |edge: &[Vec2], height: f32| SHELL.place_along(height, edge_at(edge, height));
    for end in [-1.0, 1.0] {
        SHELL.fill(b, (side, end), (blue_top, white_top), |h| (0.0, edge(&CITY_WHITE_TOP, h)), CITY_WHITE, paint, step);
        SHELL.fill(
            b,
            (side, end),
            (white_end, blue_top),
            |h| (edge(&CITY_BLUE_TOP, h), edge(&CITY_WHITE_TOP, h)),
            CITY_WHITE,
            paint,
            step,
        );
        // Behind the lamp.
        SHELL.fill(
            b,
            (side, end),
            (blue_end, white_end),
            |h| (edge(&CITY_BLUE_TOP, h), SHELL.place_across(h, LAMP_SIDE)),
            CITY_WHITE,
            paint,
            step,
        );
        SHELL.fill(b, (side, end), (blue_end, blue_top), |h| (0.0, edge(&CITY_BLUE_TOP, h)), CITY_LIGHT, paint, step);
        SHELL.fill(b, (side, end), (FRAME_TOP, blue_end), |_| (0.0, SHELL.middle()), CITY_LIGHT, paint, 1.0);
    }
}

fn add_cargo_band(b: &mut ModelBuilder, side: f32) {
    for end in [-1.0, 1.0] {
        let around = |_| (0.0, SHELL.middle());
        SHELL.fill(b, (side, end), (FRAME_TOP, CARGO_LIGHT_TOP), around, CARGO_LIGHT, 0.004, 1.0);
    }
}

fn on_wall(side: f32, x: f32, y: f32) -> Affine3A {
    moved(side_wall(side, WALL), x, y, 0.015)
}

/// Behind the lettering, in the light of the paint around it.
fn under_lettering(side: f32, x: f32, y: f32) -> Affine3A {
    moved(side_wall(side, WALL), x, y, 0.012)
}

/// So far to the right of someone looking at the end.
fn on_front(end: f32, right: f32, height: f32) -> Affine3A {
    moved(end_wall(end, SHELL.level_at(height).length + 0.02), right, height, 0.0)
}

fn add_striped_lettering(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.92);
    for side in [-1.0, 1.0] {
        // The striped logo is 2.56 m by 1.64 m, drawn with the stripes it crosses by tools/draw_vectron_logo.py.
        b.painted_picture(under_lettering(side, 3.91, 2.25), Picture::CeskeDrahyStriped, 2.56, Color::WHITE);
        b.picture(on_wall(side, -5.50, 1.87), Picture::CeskeDrahy, 0.93, BLUE);
        b.write(on_wall(side, -5.08, 1.84), "České dráhy", 0.36, BLUE, NARROW.left());
        add_frame_lettering(b, side, "91 54 7384 004-8 CZ-ČD", 1.05);
    }
    for end in [-1.0, 1.0] {
        b.picture(on_front(end, 0.0, 2.10), Picture::CeskeDrahy, 0.44, WHITE);
        b.write(on_front(end, 0.63, 2.14), "384 004-8", 0.125, WHITE, NARROW);
    }
}

fn add_city_lettering(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.92);
    for side in [-1.0, 1.0] {
        b.picture(on_wall(side, -5.26, 2.76), Picture::CeskeDrahy, 0.53, CITY_DARK);
        b.write(on_wall(side, -4.92, 2.77), "České dráhy", 0.26, CITY_SIGN, NARROW.left());
        b.write(on_wall(side, -4.92, 2.55), "Národní dopravce", 0.10, CITY_DARK, NARROW.left());
        // Both pictures are traced from the straightened side of 193 294, so they are placed by its measures.
        b.painted_picture(under_lettering(side, 1.55, 2.775), Picture::VectronSlogan, 5.5, CITY_DARK);
        b.painted_picture(under_lettering(side, 0.15, 1.915), Picture::VectronCities, 13.2, CITY_DARK);
        for (text, height) in [("EUROPEAN", 2.075), ("LOCOMOTIVE", 1.925), ("LEASING", 1.775)] {
            b.write(on_wall(side, 5.42, height), text, 0.115, CITY_DARK, NARROW.left());
        }
        add_frame_lettering(b, side, "91 80 6193 294-6 D-ELOC", 1.45);
    }
    for end in [-1.0, 1.0] {
        b.picture(on_front(end, 0.0, 2.08), Picture::CeskeDrahy, 0.36, WHITE);
        b.write(on_front(end, 0.60, 2.165), "193 294", 0.135, WHITE, NARROW);
    }
}

fn add_db_lettering(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.88);
    for side in [-1.0, 1.0] {
        b.painted_picture(under_lettering(side, 0.0, 2.33), Picture::DeutscheBahn, 0.67, WHITE);
        let mut write = |text, x, y, height| b.write(on_wall(side, x, y), text, height, WHITE, NARROW);
        write("91 51", -0.74, 1.775, 0.13);
        write("5 170 021-7", 0.10, 1.81, 0.22);
        write("PL-DBSRP", 0.0, 1.64, 0.13);
        write("3100", 0.0, 1.51, 0.13);
        // The number of the cab, beside its door.
        for end in [-1.0, 1.0] {
            write(if end > 0.0 { "1" } else { "2" }, side * end * 7.55, 1.70, 0.13);
        }
        add_frame_lettering(b, side, "91 51 5170 021-7 PL-DBSRP", 1.45);
    }
    for end in [-1.0, 1.0] {
        b.write(on_front(end, 0.0, 2.14), "5 170 021-7", 0.13, WHITE, NARROW);
        b.write(on_front(end, 0.0, 2.00), "3100", 0.13, WHITE, NARROW);
        b.painted_picture(on_front(end, 0.0, 1.74), Picture::DeutscheBahn, 0.28, WHITE);
    }
}

fn add_cargo_lettering(b: &mut ModelBuilder) {
    // Measured on the straightened side of 383 001: where each line begins, and its height.
    const SLOGAN: [(&str, f32, f32); 6] = [
        ("Napříč Evropou", -1.10, 3.03),
        ("Európán keresztül", -0.88, 2.75),
        ("Quer durch Europa", -0.62, 2.47),
        ("de-a lungul Europei", -0.38, 2.18),
        ("Europą wzdłuż i wszerz", -0.14, 1.89),
        ("Naprieč Európou", 0.10, 1.61),
    ];
    for side in [-1.0, 1.0] {
        // Traced from the same picture, so it is placed by its measures.
        b.painted_picture(under_lettering(side, -3.325, 2.33), Picture::VectronMap, 5.45, WHITE);
        for (text, x, y) in SLOGAN {
            b.write(on_wall(side, x, y), text, 0.25, WHITE, Style::narrow(0.92).left());
        }
        cargo_logo(b, on_wall(side, 3.455, 1.905), 1.15, CARGO_DARK, WHITE);
        b.write(on_wall(side, 4.17, 1.90), "Cargo", 0.64, WHITE, Style::narrow(1.0).left());
        add_frame_lettering(b, side, "91 54 7383 001-5 CZ-ČDC", 1.30);
    }
    for end in [-1.0, 1.0] {
        cargo_logo(b, on_front(end, 0.0, 2.08), 0.32, CARGO_DARK, WHITE);
        b.write(on_front(end, 0.60, 2.14), "383 001-5", 0.125, WHITE, Style::narrow(0.92));
    }
}

fn add_frame_lettering(b: &mut ModelBuilder, side: f32, number: &str, name_at: f32) {
    b.write(on_wall(side, -1.52, 1.24), "SIEMENS", 0.13, WHITE, Style::heavy().left());
    b.write(on_wall(side, -0.70, 1.24), number, 0.15, WHITE, Style::narrow(0.92).left());
    b.write(on_wall(side, name_at, 1.24), "Vectron", 0.13, WHITE, Style::USUAL.left());
}
