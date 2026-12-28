//! The types of coaches and their liveries.
//!
//! Bpee237 of České dráhy was built by RÁBA Győr. Published sizes: 24.5 m over buffers and bogie pivots 17.2 m apart
//! (atlasvozu.cz); the bogie itself is marked 2.50 m between axles. The rest is measured on photographs of
//! 61 54 20-70 005, 019 and 030, with the ten evenly spaced windows and the pivots as the scale.
//!
//! Bdmpee233 was rebuilt from Bmee248, which came from Bautzen. Both are 26.4 m long with pivots 19 m apart and axles
//! 2.6 m apart (atlasvozu.cz). Windows and doors are where the seating plan of Bdmpee233 there shows them; heights are
//! from photographs, and those of Bmee248 from one of a scale model of 51 54 21-70 058-1.
//!
//! The coaches of RegioJet have the same length and pivots. Everything else is measured on photographs of
//! 61 81 28-90 039-5 and of another one, straightened by their sixteen windows and both ends.

use super::{BLACK, Door, GLASS, HALF_WIDTH, Look, RED, STEEL, UNDERFRAME, WHITE, Window, add_boxes, on_wall, patch};
use crate::lettering::{Picture, Style};
use crate::model_builder::{ModelBuilder, at, side_wall};
use crate::tones::Tones;
use crate::vehicles::{REGIO_JET_YELLOW, regio_jet_logo};
use bevy::color::Color;
use glam::{Vec3, vec3};

const DARK: Color = Color::srgb_u8(0x23, 0x2a, 0x58);
const LIGHT: Color = Color::srgb_u8(0x00, 0x85, 0xfc);
const ALUMINIUM: Color = Color::srgb(0.78, 0.80, 0.82);
const BUTTON: Color = Color::srgb(0.05, 0.55, 0.35);
const DISPLAY: Color = Color::srgb(0.17, 0.14, 0.11);
const AMBER: Color = Color::srgb(0.95, 0.62, 0.15);
const GREEN: Color = Color::srgb_u8(0x2c, 0x7c, 0x4a);
const PALE: Color = Color::srgb_u8(0xd3, 0xd6, 0xd8);
const GREY: Color = Color::srgb_u8(0x62, 0x67, 0x6a);
const PALE_GREY: Color = Color::srgb_u8(0xac, 0xb3, 0xbc);
const NARROW: Style = Style::narrow(0.85);

/// Of the coaches of České dráhy, up to the eave.
const CORPORATE: [(f32, Color); 4] = [(1.79, WHITE), (1.93, DARK), (3.14, LIGHT), (3.28, WHITE)];
const REGIO_JET: [(f32, Color); 3] = [(1.94, REGIO_JET_YELLOW), (3.10, GREY), (3.38, REGIO_JET_YELLOW)];

pub enum Livery {
    /// Bpee237 in blue and white.
    CeskeDrahy,
    /// Bdmpee233 with room for bicycles.
    WithBicycles,
    /// Bmee248 with compartments, as it was before that.
    Green,
    /// First or second class.
    RegioJet { is_first: bool },
}

impl Livery {
    pub fn is_from_bautzen(&self) -> bool {
        matches!(self, Self::WithBicycles | Self::Green)
    }

    pub(super) fn look(&self) -> Look {
        let corporate = Look {
            length: 24.5,
            eave: 3.28,
            bands: &CORPORATE,
            roof: DARK,
            end: DARK,
            passage: [WHITE, LIGHT],
            apron: WHITE,
            door: Door {
                from: 10.80,
                to: 11.74,
                bottom: 0.69,
                colors: [DARK; 2],
                divide: 1.93,
                gutter: LIGHT,
                handrail: Some(WHITE),
            },
            windows: bpee_windows,
            window_frame: ALUMINIUM,
            details: add_bpee_details,
            equipment: |b, side| {
                let boxes = [(-5.61, -4.39, 0.45), (-4.09, -1.91, 0.45), (-0.48, 0.64, 0.36), (3.79, 4.31, 0.50)];
                add_boxes(b, side, &boxes, 2.375);
                add_boxes(b, side, &[(4.59, 6.42, 0.50)], 2.375);
            },
        };
        match self {
            Self::CeskeDrahy => corporate,
            Self::WithBicycles => Look {
                length: 26.4,
                door: Door { from: 11.58, to: 12.50, ..corporate.door },
                windows: bicycle_windows,
                details: add_bicycle_details,
                equipment: add_bautzen_equipment,
                ..corporate
            },
            Self::Green => Look {
                length: 26.4,
                bands: &[(1.90, PALE), (3.28, GREEN)],
                roof: PALE.darkened(0.04),
                end: GREEN,
                passage: [PALE, GREEN],
                apron: PALE,
                door: Door {
                    from: 11.60,
                    to: 12.50,
                    colors: [GREEN; 2],
                    gutter: GREEN,
                    handrail: Some(BLACK),
                    ..corporate.door
                },
                windows: compartment_windows,
                window_frame: PALE.lightened(0.3),
                details: add_green_details,
                equipment: add_bautzen_equipment,
                ..corporate
            },
            Self::RegioJet { is_first } => Look {
                length: 26.4,
                eave: 3.38,
                bands: &REGIO_JET,
                roof: GREY.darkened(0.08),
                end: GREY,
                passage: [GREY.darkened(0.3), REGIO_JET_YELLOW],
                apron: GREY.darkened(0.15),
                door: Door {
                    from: 11.62,
                    to: 12.54,
                    bottom: 1.24,
                    colors: [REGIO_JET_YELLOW, PALE_GREY],
                    divide: 1.94,
                    gutter: GREY.darkened(0.2),
                    handrail: None,
                },
                windows: regio_jet_windows,
                window_frame: GREY.darkened(0.3),
                details: if *is_first {
                    |b, side| add_regio_jet_details(b, side, true)
                } else {
                    |b, side| add_regio_jet_details(b, side, false)
                },
                equipment: add_skirt,
            },
        }
    }
}

fn bpee_windows(side: f32) -> Vec<Window> {
    let wide = Window { along: 0.0, middle: 2.495, width: 1.23, height: 0.93, bar: Some(2.59) };
    let mut windows: Vec<_> = (0..10).map(|i| Window { along: (i as f32 - 4.5) * 1.906, ..wide }).collect();
    // The toilets are on the left.
    if side < 0.0 {
        windows.extend([-10.05, 10.05].map(|along| Window { along, width: 0.61, ..wide }));
    }
    windows
}

fn bicycle_windows(_: f32) -> Vec<Window> {
    let wide = Window { along: 0.0, middle: 2.50, width: 1.33, height: 1.02, bar: None };
    let narrow = [-9.32, 9.32].map(|along| Window { along, width: 0.72, ..wide });
    // Only some of them can be opened.
    let nine = (-4..=4).map(|i| Window { along: i as f32 * 1.935, bar: (i % 4 == 0).then_some(2.70), ..wide });
    nine.chain(narrow).collect()
}

fn compartment_windows(_: f32) -> Vec<Window> {
    let wide = Window { along: 0.0, middle: 2.50, width: 1.38, height: 1.02, bar: Some(2.52) };
    let toilets = [-11.05, 11.05].map(|along| Window { along, middle: 2.72, width: 0.78, height: 0.52, bar: None });
    (-5..=5).map(|i| Window { along: i as f32 * 1.935, ..wide }).chain(toilets).collect()
}

fn regio_jet_windows(_: f32) -> Vec<Window> {
    let wide = Window { along: 0.0, middle: 2.50, width: 0.88, height: 1.0, bar: None };
    let row = (0..16).map(|i| Window { along: (i as f32 - 7.5) * 1.167, ..wide });
    row.chain([Window { along: 10.75, width: 0.80, ..wide }]).collect()
}

/// The buttons of the doors, and dark slots in them.
fn add_door_buttons(b: &mut ModelBuilder, side: f32, half: f32, door: f32) {
    for end in [-1.0, 1.0] {
        for spot in [-0.17, 0.17] {
            patch(b, side, (end * door + spot, 1.60), (0.05, 0.18), 0.01, 0.03, BLACK);
        }
        patch(b, side, (end * (half - 0.17), 1.55), (0.06, 0.06), 0.025, 0.02, BUTTON);
        patch(b, side, (end * (half - 0.17), 1.42), (0.06, 0.06), 0.025, 0.02, RED);
    }
}

/// A sign with a frame around it.
fn add_sign(b: &mut ModelBuilder, side: f32, at: (f32, f32), (width, height): (f32, f32), frame: Color, color: Color) {
    patch(b, side, at, (width, height), 0.04, 0.006, frame);
    patch(b, side, at, (width - 0.03, height - 0.03), 0.03, 0.01, color);
}

fn add_air_intake(b: &mut ModelBuilder, side: f32) {
    patch(b, side, (0.0, 1.36), (0.87, 0.42), 0.03, 0.012, ALUMINIUM);
    for i in 0..9 {
        patch(b, side, (0.0, 1.20 + i as f32 * 0.04), (0.79, 0.016), 0.004, 0.02, STEEL);
    }
}

fn add_owner(b: &mut ModelBuilder, side: f32, along: f32) {
    b.picture(on_wall(side, along, 1.47), Picture::CeskeDrahy, 0.54, DARK);
    b.write(on_wall(side, along + 0.35, 1.50), "České dráhy", 0.27, DARK, NARROW.left());
    b.write(on_wall(side, along + 0.35, 1.28), "Národní dopravce", 0.10, DARK, NARROW.left());
}

fn add_bpee_details(b: &mut ModelBuilder, side: f32) {
    add_door_buttons(b, side, 12.0, 11.27);
    add_air_intake(b, side);
    // The destination display is under the last window.
    patch(b, side, (8.58, 1.65), (0.72, 0.40), 0.02, 0.014, ALUMINIUM);
    patch(b, side, (8.58, 1.65), (0.58, 0.27), 0.02, 0.022, DISPLAY);
    add_owner(b, side, -7.59);
    let number = "CZ - ČD  61 54 20 - 70 019 - 2  Bpee²³⁷";
    b.write(on_wall(side, -5.41, 1.10), number, 0.12, DARK, Style::USUAL.left());
    for end in [-1.0, 1.0] {
        let mark = end * if side > 0.0 { 10.03 } else { 9.46 };
        add_sign(b, side, (mark, 2.80), (0.32, 0.34), WHITE, LIGHT);
        add_sign(b, side, (mark, 2.42), (0.32, 0.36), WHITE, LIGHT);
        b.write(on_wall(side, mark, 2.80), "2", 0.27, Color::WHITE, NARROW);
        b.write(on_wall(side, mark, 2.42), "11–78", 0.085, Color::WHITE, NARROW);
        patch(b, side, (end * 10.45, 1.52), (0.20, 0.20), 0.02, 0.012, ALUMINIUM);
    }
}

fn add_bicycle_details(b: &mut ModelBuilder, side: f32) {
    let door = 12.04;
    add_door_buttons(b, side, 12.95, door);
    add_air_intake(b, side);
    patch(b, side, (9.32, 1.66), (0.78, 0.44), 0.02, 0.014, ALUMINIUM);
    patch(b, side, (9.32, 1.68), (0.44, 0.25), 0.01, 0.022, DISPLAY);
    for (row, width) in [0.34, 0.26, 0.36].into_iter().enumerate() {
        patch(b, side, (9.32, 1.75 - row as f32 * 0.07), (width, 0.03), 0.004, 0.026, AMBER);
    }
    // Tail lamp of the last coach.
    patch(b, side, (11.05, 1.35), (0.20, 0.26), 0.03, 0.012, WHITE.lightened(0.3));
    patch(b, side, (11.03, 1.35), (0.13, 0.19), 0.01, 0.018, RED);
    add_owner(b, side, -9.0);
    let number = "CZ-ČD  61 54 20-71 010-0  Bdmpee²³³";
    b.write(on_wall(side, -5.41, 1.10), number, 0.12, DARK, Style::USUAL.left());
    b.write(on_wall(side, 9.95, 1.08), "R 150 m", 0.10, DARK, NARROW);
    for end in [-1.0, 1.0] {
        let mark = end * 10.72;
        add_sign(b, side, (mark, 2.86), (0.38, 0.40), WHITE, LIGHT);
        b.write(on_wall(side, mark, 2.86), "2", 0.36, Color::WHITE, NARROW);
        for half in [-0.10, 0.10] {
            add_sign(b, side, (mark + half, 2.55), (0.17, 0.17), WHITE, LIGHT);
            patch(b, side, (mark + half, 2.55), (0.07, 0.09), 0.02, 0.014, WHITE);
            patch(b, side, (mark + half, 2.13), (0.17, 0.17), 0.01, 0.010, DARK);
            patch(b, side, (mark + half, 2.13), (0.06, 0.10), 0.02, 0.014, WHITE);
        }
        add_sign(b, side, (mark, 2.34), (0.38, 0.15), WHITE, LIGHT);
        b.write(on_wall(side, mark, 2.34), "11–158", 0.10, Color::WHITE, NARROW);
        let on_door =
            |height: f32| on_wall(side, end * door, height) * glam::Affine3A::from_translation(Vec3::Z * 0.01);
        b.write(on_door(0.92), "NEPOSUNOVAT S VOZEM", 0.055, Color::WHITE, NARROW);
        b.write(on_door(0.85), "PŘI OTEVŘENÝCH DVEŘÍCH", 0.055, Color::WHITE, NARROW);
    }
    // Where bicycles get on.
    let sign = on_wall(side, door, 1.86) * glam::Affine3A::from_translation(Vec3::Z * 0.01);
    b.write(sign, "24k-27k", 0.09, Color::WHITE, NARROW);
    add_bicycle(b, side, (door, 1.62));
}

/// White on the dark door, in a frame.
fn add_bicycle(b: &mut ModelBuilder, side: f32, (x, y): (f32, f32)) {
    let wall = side_wall(side, HALF_WIDTH);
    let place = |right: f32, up: f32| wall.transform_point3(vec3(x + right, y + up, 0.034));
    let mut line =
        |from: (f32, f32), to: (f32, f32)| b.bar(place(from.0, from.1), place(to.0, to.1), 0.012, Color::WHITE);
    let (low, high) = ((-0.17, -0.15), (0.17, 0.15));
    for (from, to) in [(low, (high.0, low.1)), ((high.0, low.1), high), (high, (low.0, high.1)), ((low.0, high.1), low)]
    {
        line(from, to);
    }
    let (rear, front, pedals, saddle, head) =
        ((-0.085, -0.055), (0.085, -0.055), (-0.01, -0.055), (-0.04, 0.03), (0.055, 0.035));
    for (from, to) in [(rear, pedals), (rear, saddle), (saddle, pedals), (saddle, head), (pedals, head), (head, front)]
    {
        line(from, to);
    }
    for (across, up) in [rear, front] {
        let corner = |i: i32| {
            let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            (across + 0.05 * cos, up + 0.05 * sin)
        };
        for i in 0..8 {
            line(corner(i), corner(i + 1));
        }
    }
}

fn add_green_details(b: &mut ModelBuilder, side: f32) {
    b.picture(on_wall(side, -8.6, 1.47), Picture::CeskeDrahyOld, 0.60, BLACK);
    for (row, text) in ["ČD", "51 54 21-70 058-1", "Bmee"].into_iter().enumerate() {
        b.write(on_wall(side, 0.0, 1.66 - row as f32 * 0.17), text, 0.17, BLACK, NARROW);
    }
    for end in [-1.0, 1.0] {
        let mark = end * 10.52;
        add_sign(b, side, (mark, 2.84), (0.22, 0.30), PALE, GREEN);
        b.write(on_wall(side, mark, 2.84), "2", 0.27, PALE, NARROW);
        for height in [2.58, 2.36] {
            add_sign(b, side, (mark, height), (0.22, 0.18), PALE, GREEN);
            patch(b, side, (mark, height), (0.07, 0.10), 0.02, 0.014, PALE);
        }
        // Handle and a line of small print on the door.
        patch(b, side, (end * 12.30, 1.62), (0.10, 0.16), 0.01, 0.04, STEEL);
        patch(b, side, (end * 12.05, 1.30), (0.60, 0.035), 0.004, 0.028, PALE);
    }
}

fn add_bautzen_equipment(b: &mut ModelBuilder, side: f32) {
    let boxes = [(-6.6, -5.3, 0.45), (-4.6, -2.6, 0.42), (-0.6, 1.0, 0.40), (1.35, 3.25, 0.36), (5.8, 6.4, 0.55)];
    add_boxes(b, side, &boxes, 4.45);
    // The tabs over the bogies, by which it is lifted.
    for end in [-1.0, 1.0] {
        b.block(at(side * (HALF_WIDTH - 0.025), 0.86, end * 9.5), vec3(0.05, 0.24, 0.16), WHITE);
    }
}

fn add_regio_jet_details(b: &mut ModelBuilder, side: f32, is_first: bool) {
    const PRINT: Color = Color::srgb(0.42, 0.33, 0.10);
    for (mark, is_far) in [(-10.24, false), (9.85, true)] {
        b.write(on_wall(side, mark, 2.76), if is_first { "1" } else { "2" }, 0.38, PALE_GREY, Style::heavy());
        for half in [-0.09, 0.09] {
            patch(b, side, (mark + half, 2.50), (0.10, 0.07), 0.01, 0.006, PALE_GREY);
        }
        if !is_far {
            patch(b, side, (mark, 2.38), (0.24, 0.035), 0.005, 0.006, PALE_GREY);
        }
    }
    regio_jet_logo(b, on_wall(side, 8.15, 1.62), 0.32);
    // Snowflake and WiFi.
    let wall = side_wall(side, HALF_WIDTH);
    for i in 0..3 {
        let (sin, cos) = (i as f32 * std::f32::consts::PI / 3.0 + std::f32::consts::FRAC_PI_2).sin_cos();
        let tip = |way: f32| wall.transform_point3(vec3(-8.75 + way * 0.11 * cos, 1.47 + way * 0.11 * sin, 0.004));
        b.bar(tip(-1.0), tip(1.0), 0.014 + i as f32 * 0.002, GREY);
    }
    patch(b, side, (-8.35, 1.47), (0.24, 0.24), 0.12, 0.008, GREY);
    b.write(on_wall(side, -8.35, 1.47), "WiFi", 0.13, REGIO_JET_YELLOW, NARROW);
    patch(b, side, (-0.3, 1.50), (1.30, 0.42), 0.01, 0.012, BLACK.lightened(0.08));
    let (plate, number) = if is_first { ("Am", "A-RJ  Avmz") } else { ("Bm139", "A-RJ  61 81 28-90 039-5  Bmpz") };
    patch(b, side, (-1.62, 1.12), (0.44, 0.15), 0.01, 0.008, GREY);
    b.write(on_wall(side, -1.62, 1.12), plate, 0.13, REGIO_JET_YELLOW, NARROW);
    b.write(on_wall(side, -1.30, 1.12), number, 0.13, PRINT, Style::USUAL.left());
    // The destination display under the narrow window, a socket and a round lid beside the left door.
    patch(b, side, (10.72, 1.63), (0.80, 0.46), 0.02, 0.012, GREY.darkened(0.25));
    patch(b, side, (10.72, 1.63), (0.60, 0.30), 0.01, 0.018, DISPLAY);
    patch(b, side, (-11.42, 1.42), (0.14, 0.22), 0.01, 0.014, BLACK);
    patch(b, side, (-11.18, 1.42), (0.13, 0.13), 0.06, 0.014, GREY.darkened(0.3));
    for end in [-1.0, 1.0] {
        let door = end * 12.08;
        // The joint of the folding door and its handle.
        patch(b, side, (door - 0.12 * end, 2.14), (0.012, 1.78), 0.003, 0.030, GREY.darkened(0.3));
        let handle = |right: f32, up: f32| wall.transform_point3(vec3(door - end * right, up, 0.07));
        b.bar(handle(0.38, 1.98), handle(0.28, 2.02), 0.03, PALE);
        // Under the door there is an open recess with the steps.
        b.block(at(side * (HALF_WIDTH - 0.2), 1.10, side * door), vec3(0.42, 0.22, 0.92), UNDERFRAME.darkened(0.3));
    }
}

/// The long skirt over the equipment, cut back towards the bogies.
fn add_skirt(b: &mut ModelBuilder, side: f32) {
    const TOP: f32 = 0.97;
    const BOTTOM: f32 = 0.55;
    let color = GREY.darkened(0.15);
    let wall = side_wall(side, HALF_WIDTH);
    let point = |x: f32, y: f32, out: f32| wall.transform_point3(vec3(x, y, out));
    let (high, low) = (7.70, 7.35);
    let outward = Vec3::from(wall.z_axis);
    b.face(
        [point(-low, BOTTOM, -0.06), point(low, BOTTOM, -0.06), point(high, TOP, -0.01), point(-high, TOP, -0.01)],
        outward,
        color,
    );
    for end in [-1.0, 1.0] {
        let edge = [
            point(end * low, BOTTOM, -0.06),
            point(end * high, TOP, -0.01),
            point(end * high, TOP, -HALF_WIDTH),
            point(end * low, BOTTOM, -HALF_WIDTH),
        ];
        b.face(edge, Vec3::from(wall.x_axis) * end, UNDERFRAME);
    }
    let floor = [(-low, -0.06), (low, -0.06), (low, -HALF_WIDTH), (-low, -HALF_WIDTH)];
    b.face(floor.map(|(x, out)| point(x, BOTTOM, out)), Vec3::NEG_Y, UNDERFRAME);
    // A grille, taps in an opening and hooks.
    for (from, to, color) in
        [(-1.34, -0.60, BLACK.lightened(0.06)), (2.55, 3.35, BLACK), (1.70, 1.82, PALE), (2.15, 2.25, BLACK)]
    {
        let lift = |x: f32, y: f32| point(x, y, -0.05 + (y - BOTTOM) / (TOP - BOTTOM) * 0.05);
        b.face([lift(from, 0.62), lift(to, 0.62), lift(to, 0.90), lift(from, 0.90)], outward, color);
    }
    b.bar(point(2.7, 0.76, -0.01), point(3.2, 0.74, -0.01), 0.05, GLASS.lightened(0.5));
}
