//! ČKD T 478.4, class 754 "Brejlovec": diesel, named after its windscreens like spectacles. Heights
//! are above the rail top, lengths from the middle. Sizes are from the maker's drawing: 16.54 m over
//! buffers, frame 15.26 m, pivots 9 m and axles 2.4 m apart, 2.95 m wide, 4.3 m high. The rest is
//! measured on that drawing. The front is the end with the radiators.

use super::{VehicleModel, ahead, aside, steps};
use crate::lettering::{Picture, Style};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, facing, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, vec2, vec3};
use sim::math::lerp;
use std::f32::consts::{FRAC_PI_2, PI};
use std::iter;
use std::sync::LazyLock;

const PIVOT_SPACING: f32 = 9.0;
const AXLE_SPACING: f32 = 2.4;
const WHEEL_RADIUS: f32 = 0.5;
const WHEEL_CENTRE: f32 = 0.75;
const FRAME_END: f32 = 7.63;
const FRAME_BOTTOM: f32 = 1.17;
const FRAME_TOP: f32 = 1.58;
const WHITE_TOP: f32 = 1.90;
/// Here the cab steps out to the box around the windows.
const LEDGE: f32 = 2.64;
const BLUE_TOP: f32 = 3.22;
const EAVE: f32 = 3.42;
const HALF_WIDTH: f32 = 1.44;
const CAB_START: f32 = 5.74;
const LOUVRES_FROM: f32 = 3.06;
const LOUVRES_TO: f32 = 5.36;
const PLATE_AT: f32 = 0.4;
const HOOD_FROM: f32 = -2.67;
const HOOD_TO: f32 = 2.98;
/// Half of the roof from the eave to the middle, as (half width, height), and of the hood over the engine.
const ROOF: [Vec2; 7] = [
    vec2(HALF_WIDTH, EAVE),
    vec2(1.42, 3.54),
    vec2(1.34, 3.70),
    vec2(1.17, 3.85),
    vec2(0.86, 3.99),
    vec2(0.46, 4.10),
    vec2(0.0, 4.15),
];
const HOOD: [Vec2; 5] = [vec2(HALF_WIDTH, EAVE), vec2(1.36, 3.80), vec2(1.05, 4.10), vec2(0.50, 4.30), vec2(0.0, 4.33)];
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const UNDERFRAME: Color = Color::srgb(0.22, 0.21, 0.20);
const STEEL: Color = Color::srgb(0.46, 0.45, 0.44);
const GLASS: Color = Color::srgb(0.17, 0.22, 0.24);
const YELLOW: Color = Color::srgb(0.95, 0.70, 0.10);
const RED: Color = Color::srgb(0.80, 0.12, 0.10);
const WHITE: Color = Color::srgb(0.88, 0.90, 0.92);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const UNLIT: Color = Color::srgb(0.32, 0.32, 0.33);
const TAIL_LIT: Color = Color::srgb(0.95, 0.10, 0.08);
const TAIL_UNLIT: Color = Color::srgb(0.30, 0.09, 0.08);
const DARK_BLUE: Color = Color::srgb_u8(0x23, 0x2a, 0x58);
const LIGHT_BLUE: Color = Color::srgb_u8(0x00, 0x85, 0xfc);

pub enum Livery {
    /// České dráhy corporate livery: light blue between white stripes, dark blue frame, as on 754 045.
    CeskeDrahy,
    /// White cabs and a blue engine room with slanted dark blue ends, as on 754 046.
    WhiteCabs,
}

struct Paint {
    number: &'static str,
    /// From the bottom up: the stripe above the frame, the wall, the stripe below the roof.
    cab: [Color; 3],
    room: [Color; 3],
    roof: Color,
    frame: Color,
    window_frame: Color,
    handrail: Color,
    /// The ends of the engine room, if they have a colour of their own.
    slant: Option<Color>,
    ring: Color,
    /// The number is on red plates.
    has_plate: bool,
    end_logo: Color,
    has_name: bool,
}

impl Livery {
    fn paint(&self) -> Paint {
        match self {
            Self::CeskeDrahy => Paint {
                number: "754 045-3",
                cab: [WHITE, LIGHT_BLUE, WHITE],
                room: [WHITE, LIGHT_BLUE, WHITE],
                roof: Color::srgb(0.21, 0.23, 0.36),
                frame: DARK_BLUE,
                window_frame: WHITE,
                handrail: Color::srgb(0.70, 0.78, 0.88),
                slant: None,
                ring: BLACK,
                has_plate: false,
                end_logo: WHITE,
                has_name: true,
            },
            Self::WhiteCabs => Paint {
                number: "754 046-1",
                cab: [WHITE; 3],
                room: [Color::srgb_u8(0x2a, 0x86, 0xd8); 3],
                roof: Color::srgb(0.33, 0.33, 0.31),
                frame: Color::srgb(0.27, 0.27, 0.26),
                window_frame: Color::srgb_u8(0x4c, 0x9b, 0xe0),
                handrail: WHITE,
                slant: Some(Color::srgb_u8(0x1a, 0x23, 0x50)),
                ring: Color::srgb(0.70, 0.72, 0.74),
                has_plate: true,
                end_logo: DARK_BLUE,
                has_name: false,
            },
        }
    }
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));
    let paint = livery.paint();
    let body = ModelBuilder::make(|b| {
        build_body(b, &paint);
        add_text(b, &paint);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: None }
}

/// Half length of the cab to its slanting windscreens.
fn cab_length(height: f32) -> f32 {
    7.70 + (height - LEDGE) * 0.11
}

/// Half width and half length of the cab.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    (HALF_WIDTH, cab_length(height))
}

/// The ends below the windows, which lean the same way.
fn lower_length(height: f32) -> f32 {
    7.49 + (height - FRAME_TOP) * 0.11
}

/// The plane of the windscreens as someone before it sees it, with Y along its slope from a height.
fn windscreen(end: f32, height: f32) -> Affine3A {
    let right = at(-end, 0.0, 0.0);
    let up = at(0.0, 1.0, 0.11 * end).normalize();
    Affine3A::from_mat3_translation(
        Mat3::from_cols(right, up, right.cross(up)),
        at(0.0, height, cab_length(height) * end),
    )
}

/// A flat patch on a wall, just above what is below it.
fn on_wall(b: &mut ModelBuilder, side: f32, from: f32, to: f32, bottom: f32, top: f32, color: Color, proud: f32) {
    b.face(
        [
            at(side * (HALF_WIDTH + proud), bottom, from),
            at(side * (HALF_WIDTH + proud), bottom, to),
            at(side * (HALF_WIDTH + proud), top, to),
            at(side * (HALF_WIDTH + proud), top, from),
        ],
        at(side, 0.0, 0.0),
        color,
    )
}

fn build_body(b: &mut ModelBuilder, paint: &Paint) {
    for side in [-1.0, 1.0] {
        add_room(b, side, paint);
        for end in [-1.0, 1.0] {
            add_cab(b, side, end, paint);
        }
    }
    add_roof(b, paint);
    for end in [-1.0, 1.0] {
        add_end(b, end, paint);
    }
    add_frame(b, paint);
}

/// The wall of the engine room: louvres, portholes and ribs.
fn add_room(b: &mut ModelBuilder, side: f32, paint: &Paint) {
    for (bottom, top, color) in
        [(FRAME_TOP, WHITE_TOP, paint.room[0]), (WHITE_TOP, BLUE_TOP, paint.room[1]), (BLUE_TOP, EAVE, paint.room[2])]
    {
        on_wall(b, side, -CAB_START, CAB_START, bottom, top, color, 0.0);
    }
    // The boundary leans towards the cab.
    let slant_at = |height: f32| lerp(3.95, 4.40, (height - FRAME_TOP) / (EAVE - FRAME_TOP));
    let color_at = |along: f32, height: f32| match paint.slant {
        Some(slant) if along.abs() > slant_at(height) => slant,
        _ if height < WHITE_TOP => paint.room[0],
        _ if height < BLUE_TOP => paint.room[1],
        _ => paint.room[2],
    };
    if let Some(dark) = paint.slant {
        for end in [-1.0, 1.0] {
            let wall = side * (HALF_WIDTH + 0.004);
            b.face(
                [
                    at(wall, FRAME_TOP, slant_at(FRAME_TOP) * end),
                    at(wall, FRAME_TOP, CAB_START * end),
                    at(wall, EAVE, CAB_START * end),
                    at(wall, EAVE, slant_at(EAVE) * end),
                ],
                at(side, 0.0, 0.0),
                dark,
            );
        }
    }
    let one_rib = |b: &mut ModelBuilder, from: f32, to: f32, height: f32| {
        let color = color_at((from + to) / 2.0, height);
        on_wall(b, side, from, to, height, height + 0.03, color.darkened(0.30), 0.012);
        on_wall(b, side, from, to, height + 0.03, height + 0.055, color.lightened(0.18), 0.012);
    };
    let rib = |b: &mut ModelBuilder, from: f32, to: f32, height: f32| {
        // In two parts where the colour changes on the way.
        let change = -slant_at(height);
        if paint.slant.is_some() && change > from && change < to {
            one_rib(b, from, change - 0.001, height);
            one_rib(b, change + 0.001, to, height);
        } else {
            one_rib(b, from, to, height);
        }
    };
    for height in steps(1.68, 0.135, 2.62) {
        rib(b, -5.60, -2.78, height);
        rib(b, -2.04, LOUVRES_FROM - 0.10, height);
        if height < 1.90 {
            rib(b, LOUVRES_FROM - 0.05, 5.60, height);
        }
    }
    // Radiator louvres in two frames.
    let low = 1.97;
    let high = 3.25;
    let middle = (LOUVRES_FROM + LOUVRES_TO) / 2.0;
    for (from, to) in [(LOUVRES_FROM, middle - 0.03), (middle + 0.03, LOUVRES_TO)] {
        let color = color_at((from + to) / 2.0, 2.6);
        on_wall(b, side, from - 0.03, to + 0.03, low - 0.03, high + 0.03, color.darkened(0.15), 0.014);
        on_wall(b, side, from, to, low, high, color.darkened(0.60), 0.018);
        const SLATS: usize = 12;
        for i in 0..SLATS {
            let height = low + (high - low) * (i as f32 + 0.5) / SLATS as f32;
            let inner = side * (HALF_WIDTH + 0.02);
            let outer = side * (HALF_WIDTH + 0.06);
            b.face(
                [
                    at(inner, height + 0.045, from),
                    at(inner, height + 0.045, to),
                    at(outer, height - 0.02, to),
                    at(outer, height - 0.02, from),
                ],
                at(side, 1.0, 0.0),
                color.lightened(0.06),
            );
        }
    }
    for along in [2.27, 0.83, -0.61, -2.06, -3.49, -4.93] {
        let height = 2.97;
        b.cylinder(
            at(side * (HALF_WIDTH - 0.05), height, along),
            at(side * (HALF_WIDTH + 0.03), height, along),
            0.21,
            20,
            paint.ring,
        );
        b.tipped_cylinder(
            at(side * HALF_WIDTH, height, along),
            at(side * (HALF_WIDTH + 0.04), height, along),
            0.18,
            20,
            paint.ring,
            GLASS,
            false,
        );
    }
    if paint.has_plate {
        b.block(at(side * (HALF_WIDTH + 0.02), 2.36, PLATE_AT), vec3(0.03, 0.17, 0.80), RED);
    }
    // A smooth panel with a grille at its foot.
    for along in [-2.72, -2.10] {
        on_wall(b, side, along - 0.01, along + 0.01, 1.64, 2.62, paint.room[1].darkened(0.35), 0.01);
    }
    for i in 0..6 {
        on_wall(b, side, -2.62, -2.20, 1.68 + i as f32 * 0.07, 1.71 + i as f32 * 0.07, BLACK, 0.01);
    }
}

/// One side of a cab as seen from above: along the wall, round the corner, to the middle of the end.
fn outline(side: f32, end: f32, height: f32, length: f32, radius: f32, bow: f32) -> Vec<Vec3> {
    const PIECES: usize = 5;
    const ACROSS: f32 = 0.7;
    let wide = radius * ACROSS;
    let corner = (0..=PIECES).map(|i| {
        let angle = FRAC_PI_2 * i as f32 / PIECES as f32;
        at(side * (HALF_WIDTH - wide + wide * angle.cos()), height, end * (length - radius + radius * angle.sin()))
    });
    let start = at(side * HALF_WIDTH, height, end * CAB_START);
    iter::once(start).chain(corner).chain([at(0.0, height, end * (length + bow))]).collect()
}

fn add_cab(b: &mut ModelBuilder, side: f32, end: f32, paint: &Paint) {
    let lower = |height: f32| outline(side, end, height, lower_length(height), 0.50, 0.05);
    let upper = |height: f32| outline(side, end, height, cab_length(height), 0.12, 0.0);
    let mut band = |low: Vec<Vec3>, high: Vec<Vec3>, color: Color, lean: Vec3| {
        for i in 0..low.len() - 1 {
            let middle = (low[i] + low[i + 1]) / 2.0;
            let away = (middle.with_y(0.0) - at(0.0, 0.0, end * 6.6)).normalize();
            let outward = at(side * 0.2, 0.0, 0.0) + if i == 0 { at(side, 0.0, 0.0) } else { away };
            b.face([low[i], low[i + 1], high[i + 1], high[i]], outward + lean, color);
        }
    };
    band(lower(FRAME_TOP), lower(WHITE_TOP), paint.cab[0], Vec3::ZERO);
    band(lower(WHITE_TOP), lower(LEDGE), paint.cab[1], Vec3::ZERO);
    band(lower(LEDGE), upper(LEDGE), paint.cab[1].darkened(0.35), Vec3::NEG_Y * 9.0);
    band(upper(LEDGE), upper(BLUE_TOP), paint.cab[1], Vec3::ZERO);
    band(upper(BLUE_TOP), upper(EAVE), paint.cab[2], Vec3::ZERO);
    // Windows, seen from beside the locomotive.
    let wall = side_wall(side, HALF_WIDTH);
    let window = |b: &mut ModelBuilder, from: f32, to: f32, frame: Color| {
        let middle = vec2(side * end * (from + to) / 2.0, 3.08);
        b.slab_at(wall, &rounded_rect(0.10, middle, vec2(to - from + 0.08, 0.68)), 0.0, 0.014, frame, false);
        b.slab_at(wall, &rounded_rect(0.07, middle, vec2(to - from, 0.60)), 0.0, 0.022, GLASS, false);
    };
    let patch = |b: &mut ModelBuilder, from: f32, to: f32, bottom: f32, top: f32, color: Color, proud: f32| {
        on_wall(b, side, f32::min(from * end, to * end), f32::max(from * end, to * end), bottom, top, color, proud)
    };
    let door_from = 5.80;
    let door_to = 6.44;
    if let Some(slant) = paint.slant {
        // The dark end of the engine room goes on over the back of the door.
        patch(b, CAB_START, door_from, FRAME_TOP, EAVE, slant, 0.004);
        let along = side * (HALF_WIDTH + 0.004);
        b.face(
            [
                at(along, 1.70, door_from * end),
                at(along, 1.70, 5.88 * end),
                at(along, 2.60, 6.20 * end),
                at(along, 2.60, door_from * end),
            ],
            at(side, 0.0, 0.0),
            slant,
        );
    }
    window(b, 5.90, 6.32, BLACK);
    window(b, 6.58, 7.46, BLACK);
    patch(b, 7.10, 7.14, 2.79, 3.37, BLACK, 0.028);
    let gap = paint.cab[1].darkened(0.55);
    for along in [door_from, door_to] {
        patch(b, along - 0.015, along + 0.015, 1.64, 3.46, gap, 0.01);
    }
    patch(b, door_from, door_to, 3.40, 3.42, gap, 0.01);
    patch(b, door_from, door_to, 1.64, 1.67, gap, 0.01);
    patch(b, door_to - 0.22, door_to - 0.06, 2.20, 2.24, BLACK, 0.02);
    for along in [door_from - 0.10, door_to + 0.09] {
        let rail = side * (HALF_WIDTH + 0.09);
        b.bar(at(rail, 1.64, along * end), at(rail, 2.85, along * end), 0.035, paint.handrail);
        for height in [1.66, 2.83] {
            b.bar(at(rail, height, along * end), at(side * HALF_WIDTH, height, along * end), 0.03, paint.handrail);
        }
    }
    // The maker's red badge on the door.
    let badge = side * HALF_WIDTH;
    b.cylinder(at(badge, 2.36, 6.10 * end), at(badge + side * 0.015, 2.36, 6.10 * end), 0.115, 20, RED);
    b.cylinder(at(badge, 2.36, 6.10 * end), at(badge + side * 0.02, 2.36, 6.10 * end), 0.085, 20, WHITE);
    b.cylinder(at(badge, 2.36, 6.10 * end), at(badge + side * 0.025, 2.36, 6.10 * end), 0.05, 16, RED);
}

/// The roof between two places. The outlines have the same number of points.
fn add_vault(b: &mut ModelBuilder, from: (&[Vec2], f32), to: (&[Vec2], f32), color: impl Fn(usize) -> Color) {
    for side in [-1.0, 1.0] {
        let point = |(outline, along): (&[Vec2], f32), i: usize| at(side * outline[i].x, outline[i].y, along);
        for i in 0..from.0.len() - 1 {
            let corners = [point(from, i), point(from, i + 1), point(to, i + 1), point(to, i)];
            b.face(corners, at(side * 0.3, 1.0, 0.0), color(i));
        }
    }
}

/// An upright end of the roof.
fn close_vault(b: &mut ModelBuilder, outline: &[Vec2], along: f32, way: f32, color: Color) {
    for side in [-1.0, 1.0] {
        for edge in outline.windows(2) {
            let point = |x: f32, up: f32| at(side * x, up, along);
            let [low, high] = [edge[0], edge[1]];
            let corners = [point(low.x, EAVE), point(low.x, low.y), point(high.x, high.y), point(high.x, EAVE)];
            b.face(corners, at(0.0, 0.0, way), color);
        }
    }
}

fn add_roof(b: &mut ModelBuilder, paint: &Paint) {
    add_vault(b, (&ROOF, HOOD_TO), (&ROOF, CAB_START), |_| paint.roof);
    add_vault(b, (&ROOF, -CAB_START), (&ROOF, HOOD_FROM), |_| paint.roof);
    // The engine's hood, with a dark gap full of slats along its foot.
    let hood = |i: usize| if i == 0 { BLACK } else { paint.roof.lightened(0.10) };
    add_vault(b, (&HOOD, HOOD_FROM), (&HOOD, HOOD_TO), hood);
    for side in [-1.0, 1.0] {
        for i in 0..4 {
            let up = (i as f32 + 0.5) / 4.0;
            let on = HOOD[0].lerp(HOOD[1], up);
            b.block(
                at(side * (on.x + 0.01), on.y, (HOOD_FROM + HOOD_TO) / 2.0),
                vec3(0.05, 0.03, HOOD_TO - HOOD_FROM - 0.06),
                paint.roof.darkened(0.1),
            );
        }
    }
    close_vault(b, &HOOD, HOOD_TO, 1.0, paint.roof);
    close_vault(b, &HOOD, HOOD_FROM, -1.0, paint.roof);
    for end in [-1.0, 1.0] {
        // Over the cab the roof comes down to the windscreens, ever more steeply.
        const PIECES: usize = 6;
        let front = cab_length(3.55) + 0.03;
        let profile = |t: f32| {
            let height = 1.0 - 0.62 * t.powf(1.8);
            ROOF.map(|p| vec2(p.x * (1.0 - 0.03 * t * t), EAVE + (p.y - EAVE) * height))
        };
        for i in 0..PIECES {
            let [near, far] = [i, i + 1].map(|i| i as f32 / PIECES as f32);
            let along = |t: f32| lerp(CAB_START, front, t) * end;
            add_vault(b, (&profile(near), along(near)), (&profile(far), along(far)), |_| paint.roof);
        }
        close_vault(b, &profile(1.0), front * end, end, paint.window_frame);
        // The seam between cab and engine room.
        for side in [-1.0, 1.0] {
            for i in 0..ROOF.len() - 1 {
                b.bar(
                    at(side * ROOF[i].x, ROOF[i].y, CAB_START * end),
                    at(side * ROOF[i + 1].x, ROOF[i + 1].y, CAB_START * end),
                    0.05,
                    paint.roof.darkened(0.3),
                );
            }
        }
        // The big headlight sits at the end of a ridge, with a horn on either side.
        let lamp = 3.86;
        b.cylinder(at(0.0, lamp + 0.06, 6.3 * end), at(0.0, lamp, (front + 0.02) * end), 0.21, 18, paint.roof);
        b.cylinder(at(0.0, lamp, front * end), at(0.0, lamp, (front + 0.08) * end), 0.225, 20, paint.window_frame);
        b.tipped_cylinder(
            at(0.0, lamp, front * end),
            at(0.0, lamp, (front + 0.09) * end),
            0.185,
            20,
            BLACK,
            if end > 0.0 { LIT } else { UNLIT },
            end > 0.0,
        );
        for side in [-1.0, 1.0] {
            b.cylinder(at(side * 0.42, 3.93, 7.15 * end), at(side * 0.42, 3.93, 7.55 * end), 0.045, 10, BLACK);
            b.cylinder(at(side * 0.42, 3.93, 7.50 * end), at(side * 0.42, 3.93, 7.60 * end), 0.09, 12, BLACK);
            b.bar(at(side * 0.42, 3.70, 7.25 * end), at(side * 0.42, 3.93, 7.25 * end), 0.05, BLACK);
        }
    }
    // Four fans above the radiators, with a rail beside them.
    for along in [3.66, 4.78] {
        for side in [-1.0, 1.0] {
            let middle = at(side * 0.52, 0.0, along);
            b.cylinder(middle + Vec3::Y * 3.85, middle + Vec3::Y * 4.16, 0.42, 20, paint.roof.lightened(0.08));
            b.cylinder(middle + Vec3::Y * 3.90, middle + Vec3::Y * 4.165, 0.36, 20, BLACK);
            for i in 0..4 {
                let way = Quat::from_rotation_y(PI * i as f32 / 4.0) * Vec3::X * 0.35;
                b.bar(middle + Vec3::Y * 4.17 - way, middle + Vec3::Y * 4.17 + way, 0.02, STEEL);
            }
        }
    }
    let rail = |b: &mut ModelBuilder, right: f32, from: f32, to: f32| {
        b.bar(at(right, 4.27, from), at(right, 4.27, to), 0.035, BLACK);
        for along in [from, (from + to) / 2.0, to] {
            b.bar(at(right, 3.95, along), at(right, 4.27, along), 0.03, BLACK);
        }
    };
    rail(b, 0.0, 3.15, 5.35);
    // The exhaust and the steam heater's hatch at the other end.
    rail(b, 0.75, -4.7, -3.3);
    b.tipped_cylinder(at(0.0, 4.0, -3.9), at(0.0, 4.36, -3.9), 0.17, 14, UNDERFRAME, BLACK, false);
    b.block(at(0.0, 4.10, -4.9), vec3(0.9, 0.16, 0.7), paint.roof.darkened(0.15));
    for (along, right) in [(1.6, 0.95), (-1.3, 0.95), (1.6, -0.95), (-1.3, -0.95)] {
        b.bar(at(right, 4.14, along - 0.09), at(right * 0.93, 4.24, along + 0.09), 0.04, BLACK);
    }
}

fn add_end(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    // The spectacles. Without backs, so that one can look out from inside.
    let centre = 3.09;
    let place = windscreen(end, centre);
    b.slab_at(place, &rounded_rect(0.14, Vec2::ZERO, vec2(2.80, 0.94)), 0.0, 0.05, paint.window_frame, false);
    b.slab_at(place, &rounded_rect(0.09, Vec2::ZERO, vec2(2.58, 0.74)), 0.0, 0.06, BLACK, false);
    for side in [-1.0, 1.0] {
        b.slab_at(place, &rounded_rect(0.06, vec2(side * 0.635, 0.0), vec2(1.16, 0.64)), 0.0, 0.066, GLASS, false);
        b.bar(
            place.transform_point3(vec3(side * 0.62, -0.36, 0.10)),
            place.transform_point3(vec3(side * 0.18, -0.08, 0.09)),
            0.025,
            BLACK,
        );
    }
    // Below them a rail, two hooks and the socket of the heating cable.
    let front = |height: f32| lower_length(height) + 0.05;
    b.bar(
        at(-0.95, 2.52, (front(2.52) + 0.03) * end),
        at(0.95, 2.52, (front(2.52) + 0.03) * end),
        0.03,
        paint.handrail,
    );
    for side in [-1.0, 1.0] {
        b.block(at(side * 0.17, 2.34, (front(2.34) + 0.03) * end), vec3(0.07, 0.09, 0.07), STEEL);
    }
    b.block(at(0.0, 1.80, front(1.80) * end), vec3(0.34, 0.26, 0.03), paint.cab[0].darkened(0.18));
    for i in -1..=1 {
        b.block(at(i as f32 * 0.08, 1.80, (front(1.80) + 0.02) * end), vec3(0.015, 0.17, 0.01), BLACK);
    }
    // Lamps and the plate between them.
    for side in [-1.0, 1.0] {
        for (along, is_tail) in [(0.61, true), (0.86, false)] {
            let is_lit = is_tail == (end < 0.0);
            let colour =
                if is_tail { if is_lit { TAIL_LIT } else { TAIL_UNLIT } } else { if is_lit { LIT } else { UNLIT } };
            b.cylinder(
                at(side * along, 1.37, FRAME_END * end),
                at(side * along, 1.37, (FRAME_END + 0.05) * end),
                0.11,
                16,
                BLACK,
            );
            b.tipped_cylinder(
                at(side * along, 1.37, FRAME_END * end),
                at(side * along, 1.37, (FRAME_END + 0.06) * end),
                0.085,
                16,
                BLACK,
                colour,
                is_lit,
            );
        }
    }
    if paint.has_plate {
        b.block(at(0.0, 1.40, (FRAME_END + 0.015) * end), vec3(0.86, 0.20, 0.03), RED);
    }
    // The apron narrows towards the rails.
    let apron = end_wall(end, FRAME_END);
    b.slab_at(
        apron,
        &[
            vec2(-1.12, 0.28),
            vec2(1.12, 0.28),
            vec2(1.47, 0.74),
            vec2(1.47, FRAME_BOTTOM + 0.01),
            vec2(-1.47, FRAME_BOTTOM + 0.01),
            vec2(-1.47, 0.74),
        ],
        -0.12,
        0.0,
        paint.frame,
        true,
    );
    b.block(at(0.0, 0.30, (FRAME_END + 0.02) * end), vec3(2.16, 0.17, 0.05), YELLOW);
    for side in [-1.0, 1.0] {
        let wall = side * 1.44;
        let way = at(side, 0.0, 0.0);
        b.face(
            [
                at(wall, FRAME_BOTTOM, FRAME_END * end),
                at(wall, 0.74, FRAME_END * end),
                at(wall, 0.74, 7.15 * end),
                at(wall, FRAME_BOTTOM, 6.80 * end),
            ],
            way,
            paint.frame,
        );
        b.face(
            [
                at(wall, 0.74, FRAME_END * end),
                at(side * 1.12, 0.28, FRAME_END * end),
                at(side * 1.12, 0.28, 7.45 * end),
                at(wall, 0.74, 7.15 * end),
            ],
            way + Vec3::NEG_Y,
            paint.frame,
        );
        let buffer = 0.875;
        let height = 1.045;
        b.cylinder(at(side * buffer, height, FRAME_END * end), at(side * buffer, height, 7.98 * end), 0.13, 12, BLACK);
        b.cylinder(at(side * buffer, height, 7.98 * end), at(side * buffer, height, 8.20 * end), 0.09, 12, STEEL);
        b.block(at(side * buffer, height, 8.24 * end), vec3(0.60, 0.38, 0.06), BLACK);
        for (along, tap) in [(0.34, RED), (0.50, YELLOW)] {
            b.bar(at(side * along, 1.12, FRAME_END * end), at(side * along, 1.08, 7.80 * end), 0.06, tap);
            b.bar(at(side * along, 1.08, 7.78 * end), at(side * (along + 0.05), 0.66, 7.90 * end), 0.045, BLACK);
        }
        // A small red tail lamp to hang up by hand.
        b.cylinder(
            at(side * 1.02 - 0.10, 0.68, (FRAME_END + 0.06) * end),
            at(side * 1.02 + 0.10, 0.68, (FRAME_END + 0.06) * end),
            0.06,
            10,
            RED,
        );
        // Steps up to the door, the highest one in the frame.
        let door = 6.12;
        let step = side * 1.40;
        for along in [door - 0.24, door + 0.24] {
            b.bar(at(step, 0.42, along * end), at(step, FRAME_BOTTOM, along * end), 0.05, UNDERFRAME);
        }
        for tread in [0.46, 0.82] {
            b.block(at(step, tread, door * end), vec3(0.24, 0.04, 0.46), UNDERFRAME);
            b.block(at(step + side * 0.125, tread, door * end), vec3(0.015, 0.045, 0.46), YELLOW);
        }
        let frame = side * 1.476;
        for (bottom, top, color, proud) in [(1.26, 1.48, BLACK, 0.004), (1.25, 1.285, YELLOW, 0.01)] {
            b.face(
                [
                    at(frame + side * proud, bottom, (door - 0.21) * end),
                    at(frame + side * proud, bottom, (door + 0.21) * end),
                    at(frame + side * proud, top, (door + 0.21) * end),
                    at(frame + side * proud, top, (door - 0.21) * end),
                ],
                way,
                color,
            );
        }
    }
    // Coupling hook.
    b.block(at(0.0, 1.02, (FRAME_END + 0.03) * end), vec3(0.42, 0.34, 0.06), BLACK);
    b.block(at(0.0, 1.02, 7.90 * end), vec3(0.09, 0.2, 0.45), UNDERFRAME);
    b.bar(at(0.0, 0.96, 7.90 * end), at(0.0, 0.48, 7.86 * end), 0.07, UNDERFRAME);
}

fn add_frame(b: &mut ModelBuilder, paint: &Paint) {
    b.block(
        at(0.0, (FRAME_BOTTOM + FRAME_TOP) / 2.0, 0.0),
        vec3(2.95, FRAME_TOP - FRAME_BOTTOM, 2.0 * FRAME_END),
        paint.frame,
    );
    for side in [-1.0, 1.0] {
        // Jacking points above the bogies.
        for end in [-1.0, 1.0] {
            b.cylinder(
                at(side * 1.47, 1.37, PIVOT_SPACING / 2.0 * end),
                at(side * 1.55, 1.37, PIVOT_SPACING / 2.0 * end),
                0.09,
                14,
                paint.frame.darkened(0.2),
            );
        }
        // Battery boxes with warning signs.
        for i in 0..3 {
            let along = 1.0 - i as f32 * 1.12;
            b.block(at(side * 1.22, 0.70, along), vec3(0.10, 0.72, 1.04), UNDERFRAME.lightened(0.05));
            b.block(at(side * 1.275, 0.92, along), vec3(0.015, 0.05, 0.34), BLACK);
            if i < 2 {
                b.block(at(side * 1.275, 0.66, along), vec3(0.015, 0.14, 0.12), YELLOW);
            }
        }
    }
    b.block(at(0.0, 0.68, -0.12), vec3(2.36, 0.86, 3.4), UNDERFRAME);
    for along in [2.16, -2.18] {
        b.cylinder(at(-1.25, 0.84, along), at(1.25, 0.84, along), 0.29, 16, UNDERFRAME.lightened(0.08));
    }
}

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        // The frame hangs lower between the axles.
        b.block(at(side * 1.06, 0.62, 0.0), vec3(0.14, 0.26, 1.35), UNDERFRAME);
        for axle in [-1.0, 1.0] {
            let along = axle * AXLE_SPACING / 2.0;
            b.bar(at(side * 1.06, 0.62, axle * 0.60), at(side * 1.06, 0.84, axle * 1.0), 0.18, UNDERFRAME);
            b.block(at(side * 1.06, 0.86, axle * 1.42), vec3(0.14, 0.20, 0.96), UNDERFRAME);
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.07), WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                WHEEL_RADIUS,
                24,
                STEEL,
            );
            b.cylinder(
                at(side * WHEEL_CENTRE, WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.075), WHEEL_RADIUS, along),
                WHEEL_RADIUS - 0.08,
                24,
                UNDERFRAME,
            );
            b.cylinder(
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                at(side * 1.05, WHEEL_RADIUS, along),
                0.13,
                12,
                STEEL,
            );
            b.block(at(side * 1.10, WHEEL_RADIUS, along), vec3(0.18, 0.32, 0.36), BLACK);
            b.cylinder(at(side * 1.10, 0.64, along), at(side * 1.10, 0.80, along), 0.10, 10, STEEL);
            // Springs carrying the body.
            b.cylinder(at(side * 1.10, 0.72, axle * 0.42), at(side * 1.10, 1.14, axle * 0.42), 0.15, 12, STEEL);
        }
    }
    for axle in [-1.0, 1.0] {
        let along = axle * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.09, 12, STEEL);
        b.block(at(0.0, 0.55, along - axle * 0.5), vec3(1.1, 0.5, 0.65), UNDERFRAME);
    }
    b.block(at(0.0, 0.72, 0.0), vec3(2.1, 0.24, 0.5), UNDERFRAME);
}

fn add_text(b: &mut ModelBuilder, paint: &Paint) {
    const NARROW: Style = Style::narrow(0.8);
    for way in [-1.0, 1.0] {
        let plate = facing(at(0.0, 1.39, (FRAME_END + 0.04) * way), ahead(way));
        b.write(plate, paint.number, if paint.has_plate { 0.16 } else { 0.21 }, WHITE, NARROW);
        let logo = facing(at(0.0, 2.10, (lower_length(2.10) + 0.09) * way), ahead(way));
        b.picture(logo, Picture::CeskeDrahy, 0.34, paint.end_logo);
        let number = format!("CZ-ČD 92 54 2 {}", paint.number);
        b.write(facing(at(way * 1.485, 1.37, -0.9), aside(way)), &number, 0.16, WHITE, NARROW);
        // Always at the rear end, whichever side one stands on.
        let on_wall = |up: f32, along: f32| facing(at(way * (HALF_WIDTH + 0.03), up, along), aside(way));
        if paint.has_name {
            let (logo, text) = if way > 0.0 { (-5.30, -5.02) } else { (-3.75, -4.03) };
            b.picture(on_wall(2.20, logo), Picture::CeskeDrahy, 0.46, WHITE);
            b.write(on_wall(2.24, text), "České dráhy", 0.25, WHITE, NARROW.left());
            b.write(on_wall(2.05, text), "Národní dopravce", 0.10, WHITE, NARROW.left());
        } else {
            b.picture(on_wall(2.12, -3.45), Picture::CeskeDrahy, 0.62, WHITE);
            let plate = facing(at(way * (HALF_WIDTH + 0.045), 2.36, PLATE_AT), aside(way));
            b.write(plate, paint.number, 0.14, WHITE, NARROW);
        }
    }
}
