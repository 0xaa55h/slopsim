//! Units 814 + 914 "Regionova" and 814.2 + 014 + 814.2 "Regionova Trio", rebuilt by Pars nova from class 810.
//! From the maker's drawing of the shorter one: 28.44 m over buffers, axles 8 m apart, 3.42 m high and
//! 3.073 m wide; the rest is measured on it. The axles are drawn in the middle of each car, 12 cm from where
//! they are. The livery, and the middle car, are from a photograph of 814 202-8.

use crate::lettering::{Picture, Style};
use crate::model_builder::{ModelBuilder, at, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, ahead, aside};
use bevy::color::Color;
use glam::{Vec2, vec2, vec3};
use sim::math::{ceil_to_int, lerp};

use super::railcar_shell::{AXLE, Apron, RailcarShell, Window, add_bellows, add_window};
use super::shunter_parts::{add_end_gear, add_lamp, add_rail};

const END_LENGTH: f32 = 14.22;
const MIDDLE_LENGTH: f32 = 13.97;
const DOOR_BOTTOM: f32 = 0.53;
const LOW_BOTTOM: f32 = 0.40;
/// Bottom and top of the windows above the high floor.
const UPPER: (f32, f32) = (2.02, 2.91);
const WINDOW_BAR: f32 = 2.46;
/// Between these the paint is of a lighter yellow.
const LIGHT_FROM: f32 = -4.55;
const LIGHT_TO: f32 = 4.50;
const GREEN_HALF: f32 = 4.38;
const WINDSCREEN_BOTTOM: f32 = 2.05;
const WINDSCREEN_TOP: f32 = 3.07;
const PANEL_BOTTOM: f32 = 1.44;
const SHELL: RailcarShell = RailcarShell {
    arch: &[vec2(1.53, 3.00), vec2(1.50, 3.13), vec2(1.38, 3.26), vec2(1.10, 3.34), vec2(0.60, 3.40), vec2(0.0, 3.42)],
    plan: &[vec2(0.0, 0.0), vec2(0.60, 0.01), vec2(1.02, 0.06), vec2(1.24, 0.13), vec2(1.42, 0.27), vec2(1.53, 0.48)],
    nose: &[
        vec2(0.18, 6.58),
        vec2(0.55, 6.62),
        vec2(1.30, 6.68),
        vec2(2.05, 6.68),
        vec2(2.60, 6.56),
        vec2(3.07, 6.36),
        vec2(3.24, 6.18),
        vec2(3.34, 5.98),
        vec2(3.42, 5.70),
    ],
};
const ORANGE: Color = Color::srgb_u8(0xf5, 0xac, 0x17);
const YELLOW: Color = Color::srgb_u8(0xfb, 0xdf, 0x4c);
const GREEN: Color = Color::srgb_u8(0x15, 0x93, 0x5b);
const SILVER: Color = Color::srgb_u8(0xa3, 0xab, 0xb2);
const ROOF_TOP: Color = Color::srgb_u8(0xc6, 0xbd, 0x9c);
const WINDOW_FRAME: Color = Color::srgb(0.62, 0.64, 0.64);
const DARK: Color = Color::srgb(0.12, 0.12, 0.13);
const UNDER: Color = Color::srgb(0.24, 0.24, 0.24);
const GLASS: Color = Color::srgb(0.16, 0.20, 0.22);
const WHITE: Color = Color::srgb(0.95, 0.95, 0.93);
/// The cars of the units. Those that end a unit have their cab at the rear.
#[derive(Clone, Copy, PartialEq)]
pub enum Car {
    Motor,
    Control,
    TrioFront,
    TrioMiddle,
    TrioRear,
}

impl Car {
    fn has_low_floor(self) -> bool {
        matches!(self, Self::Control | Self::TrioMiddle)
    }

    fn has_cab(self) -> bool {
        self != Self::TrioMiddle
    }

    /// The end with the cab: front (1) or rear (-1). A car without one is built like those with it at the front.
    fn way(self) -> f32 {
        if matches!(self, Self::Control | Self::TrioRear) { -1.0 } else { 1.0 }
    }

    fn number(self) -> &'static str {
        match self {
            Self::Motor => "814 001-4",
            Self::Control => "914 001-3",
            Self::TrioFront => "814 202-8",
            Self::TrioMiddle => "014 001-2",
            Self::TrioRear => "814 201-0",
        }
    }
}

pub fn build(car: Car) -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b, car);
        add_text(b, car);
    });
    VehicleModel { body, bogie: &AXLE, pantograph: None, load: None }
}

/// Half width and half length of the body at a height, where the driver sits.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    (SHELL.half_width(), SHELL.reach_at(0.6, height))
}

/// Whether the car with this picture has its cab there.
pub(super) fn has_cab(icon: &str, is_at_rear: bool) -> bool {
    match icon {
        "814_cd" | "8142_cd" => !is_at_rear,
        "914_cd" | "8142_rear_cd" => is_at_rear,
        _ => false,
    }
}

/// Upper edge of the green, a hill on motor cars and a valley on the others.
fn green_at(along: f32, is_low: bool) -> f32 {
    let part = along / GREEN_HALF;
    if is_low { 1.02 + 0.96 * part * part } else { 1.96 - 0.96 * part * part }
}

fn build_body(b: &mut ModelBuilder, car: Car) {
    let is_low = car.has_low_floor();
    // Built with the cab ahead, then everything is turned round to its place.
    let way = car.way();
    let half = if car == Car::TrioMiddle { MIDDLE_LENGTH } else { END_LENGTH } / 2.0;
    let flat = half - 0.42;
    let end = RailcarShell { plan: &[Vec2::ZERO, vec2(1.53, 0.0)], nose: &[vec2(0.0, flat), vec2(4.0, flat)], ..SHELL };
    let has_cab = car.has_cab();
    let (front, rear) = match has_cab {
        false => (end, end),
        true if way > 0.0 => (SHELL, end),
        true => (end, SHELL),
    };
    let on_top = |height: f32, side: Color| if height > 3.36 { ROOF_TOP } else { side };
    let (light_from, light_to) = if way > 0.0 { (LIGHT_FROM, LIGHT_TO) } else { (-LIGHT_TO, -LIGHT_FROM) };
    for (part, color) in [((-9.0, light_from), ORANGE), ((light_from, light_to), YELLOW), ((light_to, 9.0), ORANGE)] {
        front.add_roof(b, &rear, part, |height| on_top(height, color));
    }
    for side in [-1.0, 1.0] {
        add_side(b, side, way, has_cab, is_low, flat);
    }
    let open_ends: &[f32] = if has_cab { &[-way] } else { &[-1.0, 1.0] };
    for &along in open_ends {
        let edges = (-SHELL.half_width(), SHELL.half_width());
        end.add_end_panel(b, along, |_| edges, (DOOR_BOTTOM, SHELL.eave()), 0.0, ORANGE);
        end.add_gable(b, along, ORANGE);
        add_bellows(b, along, flat, half + 0.02);
    }
    if has_cab {
        add_front(b, way, half);
    }
    add_underframe(b, way, is_low, flat);
    for along in [1.35, -1.4] {
        b.cylinder(at(0.0, 3.39, along), at(0.0, 3.50, along), 0.22, 14, ROOF_TOP.darkened(0.12));
    }
    if !is_low {
        for side in [-1.0, 1.0] {
            b.cylinder(
                at(side * 0.5, 3.36, way * -5.7),
                at(side * 0.5, 3.72, way * -5.7),
                0.035,
                8,
                Color::srgb_u8(0x2f, 0x7f, 0xb8),
            );
        }
    }
}

fn add_side(b: &mut ModelBuilder, side: f32, way: f32, has_cab: bool, is_low: bool, flat: f32) {
    let half = SHELL.half_width();
    let ahead = if has_cab { 5.50 } else { flat };
    let outward = at(side, 0.0, 0.0);
    // Seen from the cab: where the wall changes its lower edge.
    let parts = if is_low {
        vec![
            (-flat, -4.72, DOOR_BOTTOM),
            (-4.72, -3.22, 0.92),
            (-3.22, 3.22, LOW_BOTTOM),
            (3.22, 4.72, 0.92),
            (4.72, ahead, DOOR_BOTTOM),
        ]
    } else {
        vec![(-flat, -4.68, DOOR_BOTTOM), (-4.68, 4.58, 0.92), (4.58, ahead, DOOR_BOTTOM)]
    };
    for (from, to, bottom) in parts {
        // In strips, for the curve of the green.
        let strips = ceil_to_int((to - from) / 0.2);
        for i in 0..strips {
            let [start, stop] = [i, i + 1].map(|i| lerp(from, to, i as f32 / strips as f32));
            let mut piece = |from: f32, to: f32| {
                let middle = (from + to) / 2.0;
                let above = if middle > LIGHT_FROM && middle < LIGHT_TO { YELLOW } else { ORANGE };
                let point = |height: f32, along: f32| at(side * half, height, way * along);
                let mut lower = [bottom; 2];
                if middle.abs() < GREEN_HALF {
                    lower = [from, to].map(|along| green_at(along, is_low).max(bottom));
                    let corners = [point(bottom, from), point(bottom, to), point(lower[1], to), point(lower[0], from)];
                    b.face(corners, outward, GREEN);
                }
                let eave = SHELL.eave();
                b.face(
                    [point(lower[0], from), point(lower[1], to), point(eave, to), point(eave, from)],
                    outward,
                    above,
                );
            };
            // Cut where the colours change.
            let mut from = start;
            for cut in [LIGHT_FROM, -GREEN_HALF, GREEN_HALF, LIGHT_TO] {
                if cut > start && cut < stop {
                    piece(from, cut);
                    from = cut;
                }
            }
            piece(from, stop);
        }
    }
    let wall = side_wall(side, half);
    let window = |b: &mut ModelBuilder, along: f32, (bottom, top): (f32, f32), width: f32, bar: Option<f32>| {
        let window = Window { x: side * way * along, bottom, top, width, frame: WINDOW_FRAME, bar, radius: 0.06 };
        add_window(b, wall, window);
    };
    let patch = |b: &mut ModelBuilder, along: f32, height: f32, width: f32, tall: f32, proud: f32, color: Color| {
        b.block_at(moved(wall, side * way * along, height, proud / 2.0), vec3(width, tall, proud), color)
    };
    let pane = |b: &mut ModelBuilder, along: f32, bottom: f32, top: f32, width: f32| {
        b.slab_at(
            wall,
            &rounded_rect(0.07, vec2(side * way * along, (bottom + top) / 2.0), vec2(width, top - bottom)),
            0.0,
            0.02,
            GLASS,
            false,
        )
    };
    patch(b, 0.0, 1.02, 2.0 * GREEN_HALF, 0.012, 0.008, GREEN.darkened(0.3));
    b.block(
        at(side * (half + 0.005), SHELL.eave(), way * (ahead - flat) / 2.0),
        vec3(0.02, 0.02, ahead + flat),
        ORANGE.darkened(0.25),
    );
    if is_low {
        // Wide doors in the middle, on the low floor.
        for (from, to) in [(-0.70, 0.10), (0.10, 0.90)] {
            b.face(
                [
                    at(side * (half + 0.008), 1.03, way * from),
                    at(side * (half + 0.008), 1.03, way * to),
                    at(side * (half + 0.008), 2.74, way * to),
                    at(side * (half + 0.008), 2.74, way * from),
                ],
                outward,
                ORANGE,
            );
            pane(b, (from + to) / 2.0, 1.48, 2.60, 0.44);
        }
        for spot in [-0.70, 0.10, 0.90] {
            patch(b, spot, 1.59, 0.018, 2.30, 0.014, DARK);
        }
        patch(b, 0.10, 2.75, 1.60, 0.018, 0.014, DARK);
        window(b, -2.02, (1.46, 2.68), 1.30, None);
        window(b, -3.69, UPPER, 1.32, Some(WINDOW_BAR));
        window(b, -5.27, UPPER, 1.32, Some(WINDOW_BAR));
        window(b, 3.69, UPPER, 1.32, Some(WINDOW_BAR));
        if has_cab {
            window(b, 2.02, (1.46, 2.68), 1.30, None);
            window(b, 4.93, UPPER, 0.60, None);
        } else {
            window(b, 5.27, UPPER, 1.32, Some(WINDOW_BAR));
        }
    } else {
        for i in 0..5 {
            window(b, -3.69 + i as f32 * 1.483, UPPER, 1.33, Some(WINDOW_BAR));
        }
        window(b, 3.72, UPPER, 1.33, None);
        window(b, -4.94, UPPER, 0.58, None);
        for spot in [5.06, -5.85] {
            for edge in [-0.45, 0.45] {
                patch(b, spot + edge, 1.75, 0.018, 2.42, 0.012, ORANGE.darkened(0.5));
            }
            patch(b, spot, 2.96, 0.90, 0.018, 0.012, ORANGE.darkened(0.5));
            pane(b, spot, 1.65, 2.74, 0.40);
            patch(b, spot + 0.36, 1.42, 0.05, 0.16, 0.03, DARK);
            patch(b, spot, 0.62, 0.86, 0.16, 0.012, UNDER);
            b.block(at(side * 1.46, 0.42, way * spot), vec3(0.22, 0.04, 0.92), UNDER);
        }
        // The cover of the engine is painted like the wall above it.
        let cover = side_wall(side, half - 0.02);
        let x = |along: f32| side * way * along;
        b.slab_at(
            cover,
            &[vec2(x(2.60), 0.94), vec2(x(-2.20), 0.94), vec2(x(-2.02), 0.42), vec2(x(2.45), 0.42)],
            -0.12,
            0.0,
            GREEN.darkened(0.04),
            true,
        );
    }
    if !has_cab {
        return;
    }
    // The cab: its side goes round to the front, with a window that leans with it.
    SHELL.add_corner(b, (side, way), ahead, (0.55, SHELL.eave()), ORANGE);
    let on = |along: f32, height: f32, proud: f32| at(side * (half + proud), height, way * along);
    let pane = |b: &mut ModelBuilder, grow: f32, proud: f32, color: Color| {
        b.face(
            [
                on(5.58 - grow, 2.02 - grow, proud),
                on(6.05 + grow, 2.02 - grow, proud),
                on(5.88 + grow, 2.88 + grow, proud),
                on(5.58 - grow, 2.88 + grow, proud),
            ],
            outward,
            color,
        )
    };
    pane(b, 0.03, 0.008, DARK);
    pane(b, 0.0, 0.014, GLASS);
    for height in [2.16, 2.72] {
        b.bar(on(5.95, height, 0.0), on(6.10, height, 0.18), 0.022, DARK);
    }
    b.block(on(6.10, 2.46, 0.18), vec3(0.16, 0.40, 0.09), DARK);
}

fn add_front(b: &mut ModelBuilder, end: f32, half: f32) {
    let mut panel = |across: &dyn Fn(f32) -> f32, bottom: f32, top: f32, proud: f32, color: Color| {
        SHELL.add_end_panel(b, end, |height| (-across(height), across(height)), (bottom, top), proud, color);
    };
    panel(&|_| SHELL.half_width(), 0.55, SHELL.eave(), 0.0, ORANGE);
    // Silver around the windscreen, wider towards the top.
    let edge = |height: f32| lerp(0.98, 1.20, (height - PANEL_BOTTOM) / (WINDSCREEN_TOP - PANEL_BOTTOM));
    let cut_corner = |height: f32| edge(height) - (0.12 - (height - PANEL_BOTTOM)).max(0.0);
    panel(&cut_corner, PANEL_BOTTOM, PANEL_BOTTOM + 0.12, 0.010, SILVER);
    panel(&edge, PANEL_BOTTOM + 0.12, WINDSCREEN_BOTTOM, 0.010, SILVER);
    panel(&edge, WINDSCREEN_BOTTOM, WINDSCREEN_TOP, 0.010, DARK);
    panel(&|height| edge(height) - 0.07, WINDSCREEN_BOTTOM + 0.10, WINDSCREEN_TOP - 0.06, 0.016, GLASS);
    panel(&|_| 1.20, WINDSCREEN_TOP, 3.22, 0.010, SILVER);
    panel(&|_| 0.94, WINDSCREEN_BOTTOM - 0.07, WINDSCREEN_BOTTOM - 0.03, 0.022, SILVER.darkened(0.35));
    SHELL.add_gable(b, end, ORANGE);
    let apron = Apron { top: 0.55, bottom: 0.18, narrow: 1.14, behind: 5.50, color: ORANGE, edge: None };
    SHELL.add_apron(b, end, apron);
    add_lamp(b, SHELL.end_at(end, 0.0, 3.16), end, 0.0, 3.16, 0.085, false);
    let wiper = SHELL.end_at(end, 0.0, 2.20);
    b.bar(wiper.transform_point3(vec3(0.10, 2.13, 0.03)), wiper.transform_point3(vec3(0.92, 2.19, -0.03)), 0.02, DARK);
    for side in [-1.0, 1.0] {
        add_lamp(b, SHELL.end_at(end, 0.85, 1.86), end, side * 0.85, 1.86, 0.095, false);
        add_lamp(b, SHELL.end_at(end, 0.83, 1.61), end, side * 0.83, 1.61, 0.085, true);
        b.slab_at(
            SHELL.end_at(end, 1.30, 0.66),
            &rounded_rect(0.03, vec2(side * 1.27, 0.70), vec2(0.24, 0.12)),
            -0.05,
            0.03,
            DARK,
            true,
        );
        let frame = SHELL.end_at(end, 0.80, 0.80);
        add_rail(
            b,
            ORANGE,
            &[
                frame.transform_point3(vec3(side * 0.50, 0.92, 0.03)),
                frame.transform_point3(vec3(side * 0.50, 0.72, 0.16)),
                frame.transform_point3(vec3(side * 1.08, 0.72, 0.16)),
                frame.transform_point3(vec3(side * 1.08, 0.92, 0.03)),
            ],
        );
    }
    b.block(at(0.0, 1.14, end * 6.69), vec3(1.9, 0.03, 0.06), ORANGE.darkened(0.2));
    add_end_gear(b, end, 6.66, half, 1.06, None);
}

fn add_underframe(b: &mut ModelBuilder, way: f32, is_low: bool, flat: f32) {
    b.block(at(0.0, 0.94, 0.0), vec3(2.96, 0.05, 2.0 * flat - 0.9), UNDER);
    b.block(at(0.0, 0.80, 0.0), vec3(1.0, 0.20, 2.0 * flat - 0.3), UNDER);
    if is_low {
        // The low floor, with a tank before it.
        b.block(at(0.0, 0.66, 0.0), vec3(3.0, 0.52, 6.40), UNDER);
        b.block(at(0.0, 0.35, 0.0), vec3(2.7, 0.14, 5.8), UNDER.lightened(0.08));
        for side in [-1.0, 1.0] {
            b.cylinder(
                at(side * 1.05, 0.68, way * -5.0),
                at(side * 1.05, 0.68, way * -5.9),
                0.17,
                14,
                Color::srgb(0.6, 0.6, 0.58),
            );
        }
        return;
    }
    b.block(at(0.0, 0.62, way * 0.2), vec3(2.7, 0.42, 4.2), DARK);
    for side in [-1.0, 1.0] {
        // Wrapped exhaust pipes behind the engine, boxes before it.
        b.bar(
            at(side * 1.25, 0.84, way * -2.95),
            at(side * 1.20, 0.52, way * -2.10),
            0.17,
            Color::srgb(0.70, 0.69, 0.66),
        );
        b.block(at(side * 1.20, 0.66, way * 2.92), vec3(0.42, 0.40, 0.36), UNDER.lightened(0.12));
    }
}

fn add_text(b: &mut ModelBuilder, car: Car) {
    const NARROW: Style = Style::narrow(0.84);
    let number = car.number();
    let is_low = car.has_low_floor();
    let way = car.way();
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, SHELL.half_width());
        let turn = aside(side);
        let place = |along: f32, height: f32| wall.transform_point3(vec3(side * way * along, height, 0.014));
        b.picture(facing(place(if is_low { -4.02 } else { 2.10 }, 1.42), turn), Picture::CeskeDrahy, 0.50, WHITE);
        if is_low {
            b.write(facing(place(-1.75, 1.13), turn), number, 0.13, WHITE, NARROW);
        } else {
            b.write(facing(place(0.0, 1.70), turn), number, 0.17, WHITE, NARROW);
            for spot in [5.06, -5.85] {
                b.write(facing(place(spot, 1.24), turn), "2", 0.26, WHITE, NARROW);
            }
        }
        b.write(
            facing(place(if is_low { 2.4 } else { -3.0 }, 0.97), turn),
            &format!("CZ-ČD 95 54 5 {number}"),
            0.075,
            WHITE,
            NARROW,
        );
    }
    if car.has_cab() {
        let end = way;
        b.write(
            facing(SHELL.end_at(end, 0.60, 1.33).transform_point3(vec3(-0.62, 1.33, 0.02)), ahead(end)),
            number,
            0.14,
            WHITE,
            Style::narrow(1.0),
        );
    }
}
