//! Škoda S 458.0 and E 458.1, classes 210 and 111 "Žehlička": electric shunters with a cab in the middle, the
//! first for 25 kV and the second for 3 kV in the same body. Heights are above the rail top, lengths from the
//! middle. From the maker's drawing: 14.4 m over buffers, frame 13.16 m, pivots 6.3 m and axles 2.8 m apart,
//! wheels of 1.05 m, buffers 1.06 m high. The rest is measured on that drawing, colours and widths on
//! photographs of both liveries.

use crate::lettering::Style;
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, ahead, aside, cargo_logo};
use bevy::color::Color;
use glam::{Affine3A, Mat3, Vec3, vec2, vec3};
use std::sync::LazyLock;

use super::Pantograph;
use super::shunter_parts::{
    add_end_gear, add_insulator, add_lamp, add_louvre, add_pantograph, add_rail, add_steps, build_bogie,
};

const LENGTH: f32 = 14.40;
const HALF_FRAME: f32 = 6.58;
const FRAME_BOTTOM: f32 = 0.91;
const FRAME_TOP: f32 = 1.51;
/// The frame is lower on the platforms at its ends.
const PLATFORM_TOP: f32 = 1.30;
const PLATFORM_FROM: f32 = 6.02;
const CAB_HALF: f32 = 1.33;
pub(super) const WAIST: f32 = 2.97;
const CAB_TOP: f32 = 3.79;
const ROOF_TOP: f32 = 3.95;
const HOOD_TOP: f32 = 2.95;
const HOOD_WIDTH: f32 = 1.18;
/// The cabinets beside the hood are as wide as the cab.
const CABINET_WIDTH: f32 = 1.42;
const STRIPE_FROM: f32 = 2.12;
const STRIPE_TO: f32 = 2.42;
const NAVY: Color = Color::srgb_u8(0x1f, 0x2f, 0x66);
const LIGHT: Color = Color::srgb_u8(0x3a, 0x7d, 0xe2);
const YELLOW: Color = Color::srgb_u8(0xe8, 0xbb, 0x2c);
const OLD_RED: Color = Color::srgb_u8(0xd6, 0x34, 0x20);
const METAL: Color = Color::srgb(0.42, 0.43, 0.44);
const DARK: Color = Color::srgb(0.14, 0.14, 0.15);
const GLASS: Color = Color::srgb(0.17, 0.22, 0.24);
const WHITE: Color = Color::srgb(0.92, 0.92, 0.90);
const PLATE: Color = Color::srgb_u8(0xc2, 0x2f, 0x2a);
const STEEL: Color = Color::srgb(0.46, 0.46, 0.46);

#[derive(Clone, Copy, PartialEq)]
pub enum Livery {
    /// Blue with a dark cab, as on 210 047-7 of ČD Cargo.
    Cargo,
    /// Red with a cream cab, as on S 458.0044 of ČSD.
    Red,
    /// The blue one with the number of a class 111.
    Cargo111,
}

struct Paint {
    number: &'static str,
    registration: &'static str,
    hood: Color,
    hood_roof: Color,
    stripe: Option<Color>,
    cab_wall: Color,
    cab_windows: Color,
    roof: Color,
    frame: Color,
    plough: Color,
    pantograph: Color,
    step_edge: Color,
    is_historic: bool,
}

impl Livery {
    fn paint(self) -> Paint {
        let (number, registration) = match self {
            Self::Cargo => ("210 047-7", "CZ-ČDC 91 54 7 210 047-7"),
            Self::Red => ("S 458.0044", "S 458.0044"),
            Self::Cargo111 => ("111 012-1", "CZ-ČDC 91 54 7 111 012-1"),
        };
        if self == Self::Red {
            return Paint {
                number,
                registration,
                hood: OLD_RED,
                hood_roof: OLD_RED,
                stripe: None,
                cab_wall: OLD_RED,
                cab_windows: Color::srgb_u8(0xef, 0xe3, 0xbb),
                roof: Color::srgb_u8(0xa9, 0xaf, 0xae),
                frame: Color::srgb_u8(0x7b, 0x84, 0x86),
                plough: OLD_RED,
                pantograph: Color::srgb_u8(0xd9, 0x69, 0x2a),
                step_edge: Color::srgb_u8(0x7b, 0x84, 0x86),
                is_historic: true,
            };
        }
        Paint {
            number,
            registration,
            hood: LIGHT,
            hood_roof: LIGHT.lightened(0.22),
            stripe: Some(NAVY),
            cab_wall: NAVY,
            cab_windows: NAVY,
            roof: NAVY.lightened(0.05),
            frame: Color::srgb_u8(0x4b, 0x4d, 0x50),
            plough: YELLOW,
            pantograph: METAL,
            step_edge: YELLOW,
            is_historic: false,
        }
    }
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> =
        LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, 2.8, 0.525, Color::srgb(0.22, 0.22, 0.23))));
    let paint = livery.paint();
    let body = ModelBuilder::make(|b| {
        build_body(b, &paint);
        add_text(b, &paint);
    });
    let pantograph = |is_raised| ModelBuilder::make(|b| add_pantograph(b, is_raised, ROOF_TOP, 1.05, paint.pantograph));
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: Some(Pantograph { lowered: pantograph(false), raised: pantograph(true) }),
        load: None,
    }
}

/// Half width and half length of the cab, which gets smaller above the waist.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    let up = f32::max(0.0, height - WAIST) / (CAB_TOP - WAIST);
    (CABINET_WIDTH + 0.02 - 0.15 * up, CAB_HALF - 0.17 * up)
}

fn build_body(b: &mut ModelBuilder, paint: &Paint) {
    for end in [-1.0, 1.0] {
        add_hood(b, end, paint);
        add_platform(b, end, paint);
    }
    add_cab(b, paint);
    add_frame(b, paint);
}

fn add_hood(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    // The end leans out towards the top.
    let end_at = |height: f32| 5.97 + (height - FRAME_TOP) * 0.09;
    let bands = if let Some(stripe) = paint.stripe {
        vec![(FRAME_TOP, STRIPE_FROM, paint.hood), (STRIPE_FROM, STRIPE_TO, stripe), (STRIPE_TO, HOOD_TOP, paint.hood)]
    } else {
        vec![(FRAME_TOP, HOOD_TOP, paint.hood)]
    };
    for side in [-1.0, 1.0] {
        for &(low, high, color) in &bands {
            b.face(
                [
                    at(side * HOOD_WIDTH, low, end * CAB_HALF),
                    at(side * HOOD_WIDTH, low, end * end_at(low)),
                    at(side * HOOD_WIDTH, high, end * end_at(high)),
                    at(side * HOOD_WIDTH, high, end * CAB_HALF),
                ],
                at(side, 0.0, 0.0),
                color,
            );
            b.face(
                [
                    at(0.0, low, end * end_at(low)),
                    at(side * HOOD_WIDTH, low, end * end_at(low)),
                    at(side * HOOD_WIDTH, high, end * end_at(high)),
                    at(0.0, high, end * end_at(high)),
                ],
                at(0.0, 0.0, end),
                color,
            );
        }
        let wall = side_wall(side, HOOD_WIDTH);
        // To the right of someone looking at the side.
        let way = side * end;
        // Tall cabinet beside the cab, and a low one with a sloping top.
        let out = |along: f32, height: f32| vec2(way * along, height);
        b.slab_at(
            wall,
            &[
                out(CAB_HALF, FRAME_TOP),
                out(2.40, FRAME_TOP),
                out(2.40, HOOD_TOP - 0.02),
                out(CAB_HALF, HOOD_TOP - 0.02),
            ],
            0.0,
            CABINET_WIDTH - HOOD_WIDTH,
            paint.hood,
            true,
        );
        b.slab_at(
            wall,
            &[
                out(2.40, FRAME_TOP),
                out(5.15, FRAME_TOP),
                out(5.15, 1.82),
                out(3.70, 2.41),
                out(3.05, 2.41),
                out(2.40, 2.41),
            ],
            0.0,
            CABINET_WIDTH - HOOD_WIDTH,
            paint.hood,
            true,
        );
        let louvre_color = paint.hood.lightened(0.04);
        let louvre = |b: &mut ModelBuilder, along: f32, height: f32, width: f32, tall: f32, is_outer: bool| {
            let proud = if is_outer { CABINET_WIDTH - HOOD_WIDTH } else { 0.0 };
            add_louvre(b, moved(wall, way * along, height, proud), width, tall, louvre_color);
        };
        louvre(b, 1.90, 2.20, 0.60, 1.28, true);
        for spot in [2.76, 3.42, 4.06, 4.72] {
            louvre(b, spot, 2.66, 0.50, 0.40, false);
        }
        for spot in [2.76, 3.42] {
            louvre(b, spot, 2.13, 0.50, 0.46, true);
        }
        louvre(b, 4.08, 1.77, 0.52, 0.40, true);
        louvre(b, 5.62, 2.04, 0.42, 0.92, false);
        for seam in [3.09, 3.76] {
            b.block_at(
                moved(wall, way * seam, 1.95, CABINET_WIDTH - HOOD_WIDTH),
                vec3(0.014, 0.84, 0.012),
                paint.hood.darkened(0.5),
            );
        }
        // A small window by the corner, and the maker's badge.
        b.slab_at(
            wall,
            &rounded_rect(0.05, out(5.55, 2.70), vec2(0.36, 0.30)),
            0.0,
            0.02,
            paint.hood.darkened(0.2),
            true,
        );
        b.slab_at(
            wall,
            &rounded_rect(0.04, out(5.55, 2.70), vec2(0.28, 0.22)),
            0.0,
            0.03,
            Color::srgb_u8(0xc9, 0xc3, 0xa4),
            true,
        );
        b.tipped_cylinder(
            wall.transform_point3(vec3(way * 4.75, 1.74, 0.2)),
            wall.transform_point3(vec3(way * 4.75, 1.74, CABINET_WIDTH - HOOD_WIDTH + 0.012)),
            0.09,
            16,
            PLATE,
            PLATE,
            false,
        );
    }
    b.block(
        at(0.0, HOOD_TOP, end * (CAB_HALF + end_at(HOOD_TOP)) / 2.0),
        vec3(2.0 * HOOD_WIDTH + 0.06, 0.05, end_at(HOOD_TOP) - CAB_HALF + 0.05),
        paint.hood.darkened(0.06),
    );
    // The covers on the roof have sloping edges.
    for side in [-1.0, 1.0] {
        let cover = |right: f32, up: f32, along: f32| at(side * right, up, end * along);
        let low = HOOD_TOP + 0.02;
        let high = HOOD_TOP + 0.19;
        b.face(
            [cover(0.0, high, 1.75), cover(0.72, high, 1.75), cover(0.72, high, 4.10), cover(0.0, high, 4.10)],
            Vec3::Y,
            paint.hood_roof,
        );
        b.face(
            [cover(0.72, high, 1.75), cover(0.72, high, 4.10), cover(0.92, low, 4.40), cover(0.92, low, 1.55)],
            at(side, 0.6, 0.0),
            paint.hood_roof,
        );
        b.face(
            [cover(0.0, high, 4.10), cover(0.72, high, 4.10), cover(0.92, low, 4.40), cover(0.0, low, 4.40)],
            at(0.0, 0.6, end),
            paint.hood_roof,
        );
        b.face(
            [cover(0.0, high, 1.75), cover(0.72, high, 1.75), cover(0.92, low, 1.55), cover(0.0, low, 1.55)],
            at(0.0, 0.6, -end),
            paint.hood_roof,
        );
    }
    b.cylinder(at(-0.8, HOOD_TOP, end * 3.95), at(-0.8, HOOD_TOP + 0.42, end * 3.95), 0.025, 8, paint.hood_roof);
    // The end: two lamps behind one glass, louvres in the doors and small lights at the bottom.
    let face = Affine3A::from_mat3_translation(
        Mat3::from_cols(at(-end, 0.0, 0.0), at(0.0, 1.0, 0.09 * end).normalize(), at(0.0, -0.09, end).normalize()),
        at(0.0, 2.2, end * end_at(2.2)),
    );
    b.slab_at(face, &rounded_rect(0.05, vec2(0.0, 0.50), vec2(0.52, 0.30)), 0.0, 0.02, paint.hood.darkened(0.3), true);
    b.slab_at(face, &rounded_rect(0.04, vec2(0.0, 0.50), vec2(0.44, 0.23)), 0.0, 0.03, DARK, true);
    for side in [-1.0, 1.0] {
        add_lamp(b, moved(face, 0.0, 0.0, 0.01), end, side * 0.105, 0.50, 0.095, false);
        add_louvre(b, moved(face, side * 0.42, -0.12, 0.0), 0.58, 0.76, paint.hood.lightened(0.04));
        add_lamp(b, face, end, side * 0.98, -0.40, 0.085, true);
        b.block_at(moved(face, side * 0.42, 0.29, 0.02), vec3(0.62, 0.03, 0.05), paint.hood.darkened(0.2));
    }
}

fn add_cab(b: &mut ModelBuilder, paint: &Paint) {
    for side in [-1.0, 1.0] {
        let (wide, length) = cab_at(WAIST);
        let (narrow, small) = cab_at(CAB_TOP);
        let way = at(side, 0.0, 0.0);
        b.face(
            [
                at(side * wide, FRAME_TOP, -length),
                at(side * wide, FRAME_TOP, length),
                at(side * wide, WAIST, length),
                at(side * wide, WAIST, -length),
            ],
            way,
            paint.cab_wall,
        );
        b.face(
            [
                at(side * wide, WAIST, -length),
                at(side * wide, WAIST, length),
                at(side * narrow, CAB_TOP, small),
                at(side * narrow, CAB_TOP, -small),
            ],
            way,
            paint.cab_windows,
        );
        for end in [-1.0, 1.0] {
            let on = |across: f32, height: f32, along: f32| at(side * across, height, end * along);
            b.face(
                [
                    on(0.0, FRAME_TOP, length),
                    on(wide, FRAME_TOP, length),
                    on(wide, WAIST, length),
                    on(0.0, WAIST, length),
                ],
                at(0.0, 0.0, end),
                paint.cab_wall,
            );
            b.face(
                [on(0.0, WAIST, length), on(wide, WAIST, length), on(narrow, CAB_TOP, small), on(0.0, CAB_TOP, small)],
                at(0.0, 0.0, end),
                paint.cab_windows,
            );
            // One pane on either side, with a wiper out of the driver's sight.
            let front = |right: f32, height: f32, proud: f32| on(right, height, cab_at(height).1 + proud);
            let pane = |b: &mut ModelBuilder, edge: f32, proud: f32, color: Color| {
                b.face(
                    [
                        front(0.06 - edge, 3.04 - edge, proud),
                        front(1.20 + edge, 3.04 - edge, proud),
                        front(1.12 + edge, 3.66 + edge, proud),
                        front(0.06 - edge, 3.66 + edge, proud),
                    ],
                    at(0.0, 0.0, end),
                    color,
                )
            };
            pane(b, 0.03, 0.008, DARK);
            pane(b, 0.0, 0.014, GLASS);
            b.bar(front(0.16, 3.03, 0.04), front(0.72, 3.05, 0.04), 0.02, DARK);
        }
        // Seen from beside it: a window, the door, two windows.
        let wall = |x: f32, height: f32, proud: f32| at(side * (cab_at(height).0 + proud), height, side * x);
        let patch = |b: &mut ModelBuilder,
                     (left, right): (f32, f32),
                     (low, high): (f32, f32),
                     proud: f32,
                     color: Color| {
            let corners =
                [wall(left, low, proud), wall(right, low, proud), wall(right, high, proud), wall(left, high, proud)];
            b.face(corners, way, color);
        };
        // Its sides may lean above.
        let window = |b: &mut ModelBuilder, (left, right): (f32, f32), (top_left, top_right): (f32, f32)| {
            const LOW: f32 = 3.02;
            const HIGH: f32 = 3.64;
            for (edge, proud, color) in [(0.03, 0.008, DARK), (0.0, 0.014, GLASS)] {
                let low = [wall(left - edge, LOW - edge, proud), wall(right + edge, LOW - edge, proud)];
                let high = [wall(top_right + edge, HIGH + edge, proud), wall(top_left - edge, HIGH + edge, proud)];
                b.face([low[0], low[1], high[0], high[1]], way, color);
            }
        };
        window(b, (-1.18, -0.80), (-1.07, -0.80));
        window(b, (0.02, 0.55), (0.02, 0.55));
        window(b, (0.62, 1.18), (0.62, 1.07));
        let gap = paint.cab_wall.darkened(0.45);
        for spot in [-0.735, -0.055] {
            for (low, high) in [(1.92, WAIST), (WAIST, 3.68)] {
                patch(b, (spot - 0.01, spot + 0.01), (low, high), 0.008, gap);
            }
        }
        patch(b, (-0.735, -0.055), (1.92, 1.94), 0.008, gap);
        patch(b, (-0.735, -0.055), (3.66, 3.68), 0.008, gap);
        patch(b, (-0.63, -0.16), (3.00, 3.60), 0.010, DARK);
        patch(b, (-0.60, -0.19), (3.03, 3.57), 0.016, GLASS);
        patch(b, (-0.26, -0.12), (2.58, 2.62), 0.03, DARK);
        // Rails beside the door follow the wall.
        for spot in [-0.80, 0.0] {
            add_rail(
                b,
                WHITE,
                &[wall(spot, 1.62, 0.0), wall(spot, 1.66, 0.09), wall(spot, 2.90, 0.09), wall(spot, 2.98, 0.0)],
            );
        }
        // Footholds under the door, down to the frame's own steps.
        patch(b, (-0.56, -0.22), (1.68, 1.78), 0.008, DARK);
        patch(b, (-0.56, -0.22), (1.66, 1.69), 0.03, paint.step_edge);
        b.block_at(
            moved(side_wall(side, wide), 0.68, if paint.is_historic { 2.52 } else { 1.72 }, 0.01),
            vec3(0.82, 0.18, 0.03),
            if paint.is_historic { WHITE } else { PLATE },
        );
        if paint.is_historic {
            b.block_at(moved(side_wall(side, wide), 0.68, 2.52, 0.015), vec3(0.78, 0.14, 0.03), PLATE);
        }
    }
    // The roof stands out on all sides.
    b.block(at(0.0, (CAB_TOP + ROOF_TOP) / 2.0 + 0.03, 0.0), vec3(2.72, ROOF_TOP - CAB_TOP - 0.06, 2.64), paint.roof);
    for side in [-1.0, 1.0] {
        b.face(
            [
                at(side * 1.50, CAB_TOP + 0.03, -1.44),
                at(side * 1.50, CAB_TOP + 0.03, 1.44),
                at(side * 1.30, ROOF_TOP - 0.02, 1.28),
                at(side * 1.30, ROOF_TOP - 0.02, -1.28),
            ],
            at(side * 0.3, 1.0, 0.0),
            paint.roof,
        );
    }
    for end in [-1.0, 1.0] {
        b.face(
            [
                at(-1.50, CAB_TOP + 0.03, end * 1.44),
                at(1.50, CAB_TOP + 0.03, end * 1.44),
                at(1.30, ROOF_TOP - 0.02, end * 1.28),
                at(-1.30, ROOF_TOP - 0.02, end * 1.28),
            ],
            at(0.0, 1.0, end * 0.3),
            paint.roof,
        );
    }
    b.block(at(0.0, CAB_TOP + 0.015, 0.0), vec3(3.0, 0.04, 2.88), paint.roof.darkened(0.1));
    // The main switch and its insulators beside the pantograph.
    b.cylinder(at(-0.95, 4.12, -1.05), at(-0.95, 4.12, -0.15), 0.13, 14, STEEL);
    for spot in [0.15, 0.50] {
        add_insulator(b, 0.95, ROOF_TOP, 4.38, -spot);
        add_insulator(b, -0.95, ROOF_TOP, 4.38, spot);
    }
    b.bar(at(0.95, 4.40, -0.60), at(0.95, 4.40, 0.0), 0.05, STEEL);
    b.bar(at(-0.95, 4.40, 0.05), at(-0.95, 4.40, 0.60), 0.05, STEEL);
    for end in [-1.0, 1.0] {
        b.cylinder(
            at(1.15, 4.02, end * 1.05),
            at(1.15, 4.02, end * 1.38),
            0.05,
            10,
            if paint.is_historic { paint.pantograph } else { DARK },
        );
    }
}

fn add_platform(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    let place = |right: f32, up: f32, along: f32| at(right, up, end * along);
    b.block(
        place(0.0, (FRAME_BOTTOM + PLATFORM_TOP) / 2.0, (PLATFORM_FROM + HALF_FRAME) / 2.0),
        vec3(2.96, PLATFORM_TOP - FRAME_BOTTOM, HALF_FRAME - PLATFORM_FROM),
        paint.frame,
    );
    for side in [-1.0, 1.0] {
        // The frame comes down to the platform.
        b.face(
            [
                place(side * 1.48, PLATFORM_TOP - 0.01, PLATFORM_FROM),
                place(side * 1.48, PLATFORM_TOP - 0.01, 6.30),
                place(side * 1.48, FRAME_TOP, PLATFORM_FROM),
                place(side * 1.48, FRAME_TOP, PLATFORM_FROM),
            ],
            at(side, 0.0, 0.0),
            paint.frame,
        );
        b.face(
            [
                place(0.0, FRAME_TOP, PLATFORM_FROM),
                place(side * 1.48, FRAME_TOP, PLATFORM_FROM),
                place(side * 1.48, PLATFORM_TOP, 6.30),
                place(0.0, PLATFORM_TOP, 6.30),
            ],
            at(0.0, 1.0, end),
            paint.frame.lightened(0.05),
        );
        add_steps(b, side, end * 6.28, 0.42, &[0.40, 0.72, 1.04], [paint.frame, paint.step_edge], 1.44);
        // White railing: a frame across the end, a slanting bar around the corner and a post by the steps.
        add_rail(
            b,
            WHITE,
            &[
                place(side * 0.42, PLATFORM_TOP, 6.52),
                place(side * 0.42, 2.36, 6.52),
                place(side * 1.40, 2.36, 6.52),
                place(side * 1.40, PLATFORM_TOP, 6.52),
            ],
        );
        add_rail(b, WHITE, &[place(side * 0.42, 1.86, 6.52), place(side * 1.40, 1.86, 6.52)]);
        add_rail(
            b,
            WHITE,
            &[place(side * 1.40, 2.30, 6.52), place(side * 1.44, 1.95, 6.22), place(side * 1.44, PLATFORM_TOP, 6.12)],
        );
        add_rail(b, WHITE, &[place(side * 1.45, FRAME_TOP, 5.72), place(side * 1.45, 2.34, 5.72)]);
        // Plough with a painted edge.
        let blade =
            |right: f32, up: f32, proud: f32| place(side * right, up, 6.50 + proud + (0.6 - up) * 0.15 - right * 0.10);
        b.face(
            [blade(0.0, 0.62, 0.0), blade(1.10, 0.62, 0.0), blade(1.10, 0.20, 0.0), blade(0.0, 0.20, 0.0)],
            at(0.0, 0.0, end),
            if paint.is_historic { paint.plough } else { DARK },
        );
        b.face(
            [blade(0.0, 0.62, -0.02), blade(1.10, 0.62, -0.02), blade(1.10, 0.20, -0.02), blade(0.0, 0.20, -0.02)],
            at(0.0, 0.0, -end),
            DARK,
        );
        b.face(
            [blade(0.0, 0.36, 0.01), blade(1.10, 0.36, 0.01), blade(1.10, 0.20, 0.01), blade(0.0, 0.20, 0.01)],
            at(0.0, 0.0, end),
            paint.plough,
        );
    }
    if !paint.is_historic {
        b.block(place(0.0, 1.62, 6.54), vec3(0.86, 0.20, 0.03), PLATE);
    }
    add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, 1.06, paint.is_historic.then_some(WHITE));
    // Air tank across the frame.
    b.cylinder(place(-1.20, 0.56, 5.72), place(1.20, 0.56, 5.72), 0.27, 16, DARK.lightened(0.08));
}

fn add_frame(b: &mut ModelBuilder, paint: &Paint) {
    const HALF: f32 = 1.48;
    b.block(
        at(0.0, (FRAME_BOTTOM + FRAME_TOP) / 2.0, 0.0),
        vec3(2.0 * HALF, FRAME_TOP - FRAME_BOTTOM, 2.0 * PLATFORM_FROM),
        paint.frame,
    );
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF);
        let beam = |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, proud: f32, color: Color| {
            b.block_at(moved(wall, x, y, proud / 2.0), vec3(width, height, proud), color)
        };
        // Flanges and ribs of the plate.
        for height in [FRAME_BOTTOM + 0.02, FRAME_TOP - 0.02] {
            beam(b, 0.0, height, 2.0 * PLATFORM_FROM, 0.045, 0.045, paint.frame.darkened(0.1));
        }
        for i in -5..=5 {
            beam(
                b,
                i as f32 * 1.10,
                (FRAME_BOTTOM + FRAME_TOP) / 2.0,
                0.03,
                FRAME_TOP - FRAME_BOTTOM,
                0.03,
                paint.frame.darkened(0.12),
            );
        }
        // Footholds under the door.
        for height in [1.13, 1.40] {
            beam(b, -0.39, height, 0.34, 0.10, 0.012, DARK);
            beam(b, -0.39, height - 0.055, 0.34, 0.02, 0.05, paint.step_edge);
        }
        for along in [-0.60, -0.18] {
            b.bar(
                wall.transform_point3(vec3(along, 0.40, -0.02)),
                wall.transform_point3(vec3(along, FRAME_BOTTOM, -0.02)),
                0.035,
                paint.frame,
            );
        }
        for height in [0.42, 0.68] {
            beam(b, -0.39, height, 0.42, 0.03, 0.03, paint.step_edge);
        }
        // Cabinet beside them, and small signs.
        b.block(at(side * 1.20, 0.62, side * 0.45), vec3(0.50, 0.50, 0.90), DARK.lightened(0.10));
        b.block(at(side * 1.456, 0.72, side * 0.45), vec3(0.012, 0.09, 0.34), YELLOW);
        beam(b, 4.95, 1.20, 0.36, 0.36, 0.035, DARK);
    }
    b.block(at(0.0, 0.66, 0.0), vec3(1.9, 0.52, 1.5), DARK);
}

fn add_text(b: &mut ModelBuilder, paint: &Paint) {
    const NARROW: Style = Style::narrow(0.86);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, CABINET_WIDTH + 0.02);
        let turn = aside(side);
        let write = |b: &mut ModelBuilder, text: &str, x: f32, y: f32, height: f32, color: Color, proud: f32| {
            b.write(facing(wall.transform_point3(vec3(x, y, proud)), turn), text, height, color, NARROW)
        };
        if paint.is_historic {
            write(b, "ČSD", 0.68, 2.78, 0.17, WHITE, 0.012);
            write(b, paint.number, 0.68, 2.52, 0.13, WHITE, 0.036);
        } else {
            cargo_logo(
                b,
                facing(wall.transform_point3(vec3(0.24, 2.56, 0.012)), turn),
                0.32,
                WHITE,
                LIGHT.lightened(0.1),
            );
            b.write(
                facing(wall.transform_point3(vec3(0.45, 2.56, 0.012)), turn),
                "Cargo",
                0.25,
                LIGHT.lightened(0.1),
                NARROW.left(),
            );
            write(b, "SOKV – ČESKÉ BUDĚJOVICE", 0.60, 2.22, 0.06, WHITE, 0.012);
            write(b, paint.number, 0.68, 1.72, 0.15, WHITE, 0.03);
        }
        b.write(
            facing(side_wall(side, 1.48).transform_point3(vec3(2.75, 1.20, 0.036)), turn),
            paint.registration,
            0.12,
            WHITE,
            NARROW,
        );
    }
    if paint.is_historic {
        return;
    }
    for end in [-1.0, 1.0] {
        b.write(facing(at(0.0, 1.62, end * 6.56), ahead(end)), paint.number, 0.165, WHITE, NARROW);
        cargo_logo(b, facing(at(-end * 0.72, 2.72, end * 6.09), ahead(end)), 0.20, WHITE, NAVY);
    }
}
