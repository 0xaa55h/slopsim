//! Škoda 69E, class 362 "Eso", and class 163 "Peršing", which has the same body. Heights are above
//! the rail top. Published sizes: 16.8 m over buffers, 2.94 m wide, 4.625 m high with pantographs
//! down, bogie pivots 8.3 m and bogie axles 3.2 m apart. The rest is measured on photographs, of
//! which the closest to a side view shows 162 114, whose body is the same.

use super::{Pantograph, VehicleModel, ahead, aside, steps};
use crate::lettering::{Align, Picture, Style, Weight};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, facing};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Vec3, vec3};
use sim::math::lerp;
use sim::tracks::{RAIL_TOP, WIRE_HEIGHT};
use std::sync::LazyLock;

pub enum Livery {
    /// Blue with a yellow band, as delivered and on 362 078.
    Original,
    /// České dráhy corporate livery: light blue between white stripes, dark blue roof and frame, as on 362 057.
    CeskeDrahy,
    /// RegioJet yellow with dark grey, as on 362 219.
    RegioJet,
    /// Class 163 in green with a cream band, as on 163 048.
    PershingGreen,
    /// Class 163 in the corporate livery with red number plates, as on 163 029.
    PershingCeskeDrahy,
}

const AXLE_SPACING: f32 = 3.2;
const WHEEL_RADIUS: f32 = 0.625;
const WHEEL_CENTRE: f32 = 0.75;
const ROOF_TOP: f32 = 3.80;
const BODY_BOTTOM: f32 = 1.20;
const LAMP_BAND_TOP: f32 = 1.58;
pub(super) const WAIST: f32 = 2.22;
pub(super) const WALL_TOP: f32 = 3.38;
const END_TOP: f32 = 3.58;
/// Between the cabs, where the wall is ribbed.
const ROOM_END: f32 = 5.53;
const HATCH_END: f32 = 1.92;
/// Half width and half length of the body by height, measured on a side view with the 8.3 m
/// between the bogie marks as the scale. It is widest at the waist, the ends lean back above
/// and below it, and the roof slopes down over the cabs.
const SHAPE: [Outline; 5] = [
    outline(BODY_BOTTOM, 1.43, 7.65),
    outline(WAIST, 1.47, 7.78),
    outline(WALL_TOP, 1.39, 7.57),
    outline(END_TOP, 1.19, 7.42),
    outline(ROOF_TOP, 0.97, 5.80),
];

/// Half of its width and of its length.
#[derive(Clone, Copy)]
struct Outline {
    height: f32,
    width: f32,
    length: f32,
}

const fn outline(height: f32, width: f32, length: f32) -> Outline {
    Outline { height, width, length }
}

const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const UNDERFRAME: Color = Color::srgb(0.20, 0.19, 0.18);
const STEEL: Color = Color::srgb(0.46, 0.45, 0.44);
const BRIGHT: Color = Color::srgb(0.66, 0.68, 0.70);
const GLASS: Color = Color::srgb(0.20, 0.30, 0.34);
const YELLOW: Color = Color::srgb(0.95, 0.68, 0.10);
const PLATE: Color = Color::srgb(0.72, 0.08, 0.10);
const INSULATOR: Color = Color::srgb(0.45, 0.17, 0.11);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const TAIL_LIT: Color = Color::srgb(0.95, 0.10, 0.08);
const UNLIT: Color = Color::srgb(0.32, 0.32, 0.33);
const TAIL_UNLIT: Color = Color::srgb(0.30, 0.09, 0.08);

/// Stripes of colour from the bottom up, each reaching to its top.
#[derive(Clone)]
struct Bands(Vec<(f32, Color)>);

impl Bands {
    /// By the lamps, below the waist, above it, and the bevel of the roof.
    fn usual(lamps: Color, low: Color, high: Color, bevel: Color) -> Self {
        Self(vec![(LAMP_BAND_TOP, lamps), (WAIST, low), (WALL_TOP, high), (ROOF_TOP, bevel)])
    }

    fn at(&self, height: f32) -> Color {
        let stripe = self.0.iter().find(|(top, _)| height < *top).or(self.0.last());
        stripe.map_or(BLACK, |(_, color)| *color)
    }
}

struct Paint {
    number: &'static str,
    end: Bands,
    cab: Bands,
    room: Bands,
    roof: Color,
    frame: Color,
    panel: Color,
    /// Around the windscreen, and behind the lamps.
    mask: Option<Color>,
    lamp_band: Option<Color>,
    /// A painted frame around each windscreen instead of bare rubber.
    window_frame: Option<Color>,
    /// The number is painted on the ends in this colour, instead of a red plate.
    end_number: Option<Color>,
    handrail: Option<Color>,
    /// Around the louvres on the roof.
    hatch: Color,
    lettering: fn(&mut ModelBuilder),
}

impl Livery {
    fn paint(&self) -> Paint {
        match self {
            Self::Original => original(),
            Self::CeskeDrahy => ceske_drahy(),
            Self::RegioJet => regio_jet(),
            Self::PershingGreen => pershing_green(),
            Self::PershingCeskeDrahy => Paint { number: "163 029-2", end_number: None, ..ceske_drahy() },
        }
    }
}

fn original() -> Paint {
    const BLUE: Color = Color::srgb(0.10, 0.49, 0.80);
    const BAND: Color = Color::srgb(0.97, 0.70, 0.13);
    const ROOF: Color = Color::srgb(0.70, 0.72, 0.73);
    let side = Bands::usual(BLUE, BAND, BLUE, ROOF);
    Paint {
        number: "362 078-8",
        end: Bands::usual(BLUE, BAND, BLUE, BLUE),
        cab: side.clone(),
        room: side,
        roof: ROOF,
        frame: BLUE,
        panel: Color::srgb(0.19, 0.14, 0.12),
        mask: None,
        lamp_band: None,
        window_frame: None,
        end_number: None,
        handrail: None,
        hatch: BRIGHT,
        lettering: |_| {},
    }
}

fn ceske_drahy() -> Paint {
    // Heights of the stripes measured on a photograph of 362 057.
    const LOWER_WHITE: f32 = 1.72;
    const END_BAND: f32 = 2.13;
    const BLUE_TOP: f32 = 3.28;
    const DARK: Color = Color::srgb_u8(0x23, 0x2a, 0x58);
    const LIGHT: Color = Color::srgb_u8(0x00, 0x85, 0xfc);
    const MIDDLE: Color = Color::srgb_u8(0x00, 0x62, 0xd6);
    const WHITE: Color = Color::srgb(0.88, 0.90, 0.92);
    let side = Bands(vec![(LOWER_WHITE, WHITE), (BLUE_TOP, LIGHT), (WALL_TOP, WHITE), (ROOF_TOP, DARK)]);
    Paint {
        number: "362 057-2",
        end: Bands(vec![(LOWER_WHITE, WHITE), (END_BAND, MIDDLE), (WALL_TOP, LIGHT), (ROOF_TOP, DARK)]),
        cab: side.clone(),
        room: side,
        roof: DARK,
        frame: DARK,
        panel: Color::srgb(0.17, 0.13, 0.11),
        window_frame: Some(WHITE),
        end_number: Some(DARK),
        handrail: Some(WHITE),
        hatch: DARK.lightened(0.2),
        lettering: add_ceske_drahy_lettering,
        ..original()
    }
}

fn regio_jet() -> Paint {
    const YELLOW: Color = Color::srgb(1.0, 0.72, 0.02);
    const GREY: Color = Color::srgb(0.23, 0.27, 0.31);
    let end = Bands::usual(YELLOW, YELLOW, YELLOW, YELLOW);
    Paint {
        number: "362 219-8",
        end: end.clone(),
        cab: end,
        room: Bands::usual(YELLOW, YELLOW, GREY, GREY),
        roof: GREY,
        frame: Color::srgb(0.20, 0.23, 0.26),
        panel: Color::srgb(0.30, 0.35, 0.39),
        mask: Some(GREY),
        lamp_band: Some(Color::srgb(0.55, 0.57, 0.58)),
        lettering: add_regio_jet_lettering,
        ..original()
    }
}

fn pershing_green() -> Paint {
    const GREEN: Color = Color::srgb(0.02, 0.40, 0.29);
    const CREAM: Color = Color::srgb(0.93, 0.87, 0.68);
    const ROOF: Color = Color::srgb(0.68, 0.69, 0.67);
    let side = Bands::usual(GREEN, CREAM, GREEN, ROOF);
    Paint {
        number: "163 048-2",
        end: Bands::usual(GREEN, CREAM, GREEN, GREEN),
        cab: side.clone(),
        room: side,
        roof: ROOF,
        frame: GREEN,
        window_frame: Some(CREAM),
        lettering: add_pershing_lettering,
        ..original()
    }
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));
    let paint = livery.paint();
    let body = ModelBuilder::make(|b| {
        build_body(b, &paint);
        // The front one is never used.
        build_pantograph(b, false, 1.0);
        add_text(b, &paint);
    });
    let rear = |is_raised| ModelBuilder::make(|b| build_pantograph(b, is_raised, -1.0));
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: Some(Pantograph { lowered: rear(false), raised: rear(true) }),
        load: None,
    }
}

/// The body at a height.
fn shape_at(height: f32) -> Outline {
    let above = SHAPE.iter().skip(1).position(|outline| height <= outline.height);
    let Some(i) = above else { return SHAPE[SHAPE.len() - 1] };
    let (low, high) = (&SHAPE[i], &SHAPE[i + 1]);
    let t = (height - low.height) / (high.height - low.height);
    Outline { height, width: lerp(low.width, high.width, t), length: lerp(low.length, high.length, t) }
}

/// Half width and half length of the body at a height.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    let shape = shape_at(height);
    (shape.width, shape.length)
}

/// A patch on the front (end 1) or rear (end -1), following its slope.
fn on_end(b: &mut ModelBuilder, end: f32, left: f32, right: f32, bottom: f32, top: f32, color: Color, proud: f32) {
    let low = shape_at(bottom).length + proud;
    let high = shape_at(top).length + proud;
    b.face(
        [
            at(left * end, bottom, low * end),
            at(right * end, bottom, low * end),
            at(right * end, top, high * end),
            at(left * end, top, high * end),
        ],
        at(0.0, 0.0, end),
        color,
    );
}

/// A patch on the right (side 1) or left (side -1), following its slope.
fn on_side(b: &mut ModelBuilder, side: f32, from: f32, to: f32, bottom: f32, top: f32, color: Color, proud: f32) {
    let low = shape_at(bottom).width + proud;
    let high = shape_at(top).width + proud;
    b.face(
        [
            at(low * side, bottom, from),
            at(low * side, bottom, to),
            at(high * side, top, to),
            at(high * side, top, from),
        ],
        at(side, 0.0, 0.0),
        color,
    );
}

fn build_body(b: &mut ModelBuilder, paint: &Paint) {
    // Shell, split where the shape bends or the colour changes.
    let stripes = [&paint.end, &paint.cab, &paint.room].into_iter().flat_map(|bands| &bands.0);
    let mut heights: Vec<f32> = SHAPE.iter().map(|o| o.height).chain(stripes.map(|(top, _)| *top)).collect();
    heights.sort_by(f32::total_cmp);
    heights.dedup();
    for (&bottom, &top) in heights.iter().zip(&heights[1..]) {
        let Outline { width: low, length: low_length, .. } = shape_at(bottom);
        let Outline { width: high, length: high_length, .. } = shape_at(top);
        for way in [-1.0, 1.0] {
            let outward = at(0.0, 0.2, way);
            b.face(
                [
                    at(-low, bottom, low_length * way),
                    at(low, bottom, low_length * way),
                    at(high, top, high_length * way),
                    at(-high, top, high_length * way),
                ],
                outward,
                if bottom >= END_TOP { paint.roof } else { paint.end.at(bottom) },
            );
            on_side(b, way, -ROOM_END, ROOM_END, bottom, top, paint.room.at(bottom), 0.0);
            for end in [-1.0, 1.0] {
                b.face(
                    [
                        at(low * way, bottom, ROOM_END * end),
                        at(low * way, bottom, low_length * end),
                        at(high * way, top, high_length * end),
                        at(high * way, top, ROOM_END * end),
                    ],
                    at(way, 0.2, 0.0),
                    paint.cab.at(bottom),
                );
            }
        }
    }
    let Outline { width: roof_width, length: roof_length, .. } = shape_at(ROOF_TOP);
    b.face(
        [
            at(-roof_width, ROOF_TOP, -roof_length),
            at(roof_width, ROOF_TOP, -roof_length),
            at(roof_width, ROOF_TOP, roof_length),
            at(-roof_width, ROOF_TOP, roof_length),
        ],
        Vec3::Y,
        paint.roof,
    );
    for end in [-1.0, 1.0] {
        add_end(b, end, paint);
    }
    for side in [-1.0, 1.0] {
        add_side(b, side, paint);
    }
    add_roof(b, paint);
    // Main frame, a deep band below the body, and the boxes between the bogies.
    b.block(at(0.0, 1.02, 0.0), vec3(2.82, 0.36, 15.14), paint.frame);
    b.block(at(0.0, 0.64, 0.0), vec3(2.5, 0.42, 2.7), UNDERFRAME);
    b.block(at(0.0, 0.45, 0.0), vec3(2.3, 0.14, 2.4), UNDERFRAME);
    for side in [-1.0, 1.0] {
        for i in 0..9 {
            b.block(at(side * 1.26, 0.64, -1.2 + i as f32 * 0.3), vec3(0.04, 0.38, 0.05), BLACK);
        }
    }
}

fn add_end(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    if let Some(mask) = paint.mask {
        on_end(b, end, -1.31, 1.31, WAIST, WALL_TOP, mask, 0.006);
        on_end(b, end, -1.20, 1.20, WALL_TOP, 3.50, mask, 0.006);
    }
    if let Some(lamp_band) = paint.lamp_band {
        on_end(b, end, -1.30, 1.30, 1.24, LAMP_BAND_TOP, lamp_band, 0.006);
    }
    // Step along the bottom edge.
    b.block(at(0.0, 1.21, (shape_at(1.21).length + 0.05) * end), vec3(2.7, 0.04, 0.16), paint.end.at(BODY_BOTTOM));
    for side in [-1.0, 1.0] {
        let left = |inner: f32, outer: f32| if side > 0.0 { inner } else { -outer };
        let right = |inner: f32, outer: f32| if side > 0.0 { outer } else { -inner };
        // Windscreen in its rubber, with a wiper and a rail below.
        if let Some(frame) = paint.window_frame {
            on_end(b, end, left(0.03, 1.32), right(0.03, 1.32), 2.60, WALL_TOP, frame, 0.012);
        } else {
            on_end(b, end, left(0.07, 1.27), right(0.07, 1.27), 2.64, 3.37, BLACK, 0.012);
        }
        on_end(b, end, left(0.11, 1.23), right(0.11, 1.23), 2.68, 3.33, GLASS, 0.02);
        let glass = shape_at(2.68).length + 0.05;
        b.bar(
            at(side * 0.72 * end, 2.55, (glass + 0.03) * end),
            at(side * 0.16 * end, 2.80, (glass - 0.01) * end),
            0.025,
            BLACK,
        );
        b.bar(
            at(side * 0.75 * end, 2.56, (glass + 0.06) * end),
            at(side * 1.28 * end, 2.56, (glass + 0.06) * end),
            0.03,
            BLACK,
        );
        // Inner lamps are headlights, outer ones tail lights.
        let face = shape_at(1.41).length;
        for (along, is_tail) in [(1.13, true), (0.84, false)] {
            let is_lit = is_tail == (end < 0.0);
            let colour =
                if is_tail { if is_lit { TAIL_LIT } else { TAIL_UNLIT } } else { if is_lit { LIT } else { UNLIT } };
            b.cylinder(
                at(side * along, 1.41, (face - 0.05) * end),
                at(side * along, 1.41, (face + 0.05) * end),
                0.135,
                12,
                BLACK,
            );
            b.tipped_cylinder(
                at(side * along, 1.41, face * end),
                at(side * along, 1.41, (face + 0.06) * end),
                0.105,
                12,
                BLACK,
                colour,
                is_lit,
            );
        }
        // Handrail at the corner.
        b.bar(
            at(side * 1.38, 1.42, (face + 0.10) * end),
            at(side * 1.40, 2.12, (shape_at(2.12).length + 0.08) * end),
            0.03,
            paint.handrail.unwrap_or(paint.end.at(LAMP_BAND_TOP)),
        );
        // Buffers.
        let buffer_at = 0.875;
        b.cylinder(at(side * buffer_at, 1.06, 7.55 * end), at(side * buffer_at, 1.06, 8.1 * end), 0.13, 12, UNDERFRAME);
        b.cylinder(at(side * buffer_at, 1.06, 8.1 * end), at(side * buffer_at, 1.06, 8.34 * end), 0.09, 12, STEEL);
        b.block(at(side * buffer_at, 1.06, 8.37 * end), vec3(0.64, 0.40, 0.06), BLACK);
        // Snow plough: a blade with a cut corner on either side of the coupling.
        let blade = 7.74 * end;
        b.block(at(side * 0.72, 0.45, blade), vec3(0.94, 0.44, 0.06), YELLOW);
        for way in [-1.0, 1.0] {
            b.face(
                [
                    at(side * 1.19, 0.23, blade),
                    at(side * 1.19, 0.67, blade),
                    at(side * 1.40, 0.67, blade),
                    at(side * 1.33, 0.45, blade),
                ],
                at(0.0, 0.0, way),
                YELLOW,
            );
        }
        b.bar(at(side * 0.74, 0.60, 7.70 * end), at(side * 0.74, 0.95, 7.45 * end), 0.14, UNDERFRAME);
        // Brake hoses, red and yellow at the tap.
        for (along, tap) in [(0.36, PLATE), (0.50, YELLOW)] {
            b.bar(at(side * along, 1.02, 7.62 * end), at(side * along, 1.0, 7.78 * end), 0.06, tap);
            b.bar(at(side * along, 1.0, 7.76 * end), at(side * (along + 0.03), 0.62, 7.88 * end), 0.045, BLACK);
        }
        // Air tank and the steps to the door.
        b.cylinder(at(side * 0.75, 0.54, 6.92 * end), at(side * 1.32, 0.54, 6.92 * end), 0.25, 14, UNDERFRAME);
        for step in [0.44, 0.72] {
            b.block(at(side * 1.30, step, 6.44 * end), vec3(0.24, 0.035, 0.40), YELLOW);
        }
        for along in [6.24, 6.64] {
            b.bar(at(side * 1.32, 0.40, along * end), at(side * 1.32, 0.86, along * end), 0.03, UNDERFRAME);
        }
    }
    // Coupling hook.
    b.cylinder(at(0.0, 1.04, 7.5 * end), at(0.0, 1.04, 7.72 * end), 0.19, 12, BLACK);
    b.block(at(0.0, 1.0, 7.93 * end), vec3(0.09, 0.2, 0.45), UNDERFRAME);
    b.bar(at(0.0, 0.95, 7.9 * end), at(0.0, 0.45, 7.86 * end), 0.07, UNDERFRAME);
    // Top light with its two lamps, and the number plate.
    on_end(b, end, -0.25, 0.25, 2.32, 2.54, BLACK, 0.02);
    for side in [-1.0, 1.0] {
        b.tipped_cylinder(
            at(side * 0.115, 2.43, shape_at(2.43).length * end),
            at(side * 0.115, 2.43, (shape_at(2.43).length + 0.04) * end),
            0.09,
            12,
            BLACK,
            if end > 0.0 { LIT } else { UNLIT },
            end > 0.0,
        );
    }
    if paint.end_number.is_none() {
        on_end(b, end, -0.50, 0.50, 1.29, 1.51, PLATE, 0.02);
    }
}

/// The left side has one long panel, the right one ribs all the way up and four portholes.
fn add_side(b: &mut ModelBuilder, side: f32, paint: &Paint) {
    let has_panel = side < 0.0;
    let rib = |b: &mut ModelBuilder, from: f32, to: f32, height: f32, bands: &Bands| {
        on_side(b, side, from, to, height, height + 0.025, bands.at(height).darkened(0.28), 0.012)
    };
    for height in steps(1.30, 0.115, if has_panel { 2.36 } else { 3.32 }) {
        rib(b, -ROOM_END + 0.03, ROOM_END - 0.03, height, &paint.room);
    }
    if has_panel {
        on_side(b, side, -5.50, 5.50, 2.38, 3.20, paint.panel.darkened(0.45), 0.014);
        on_side(b, side, -5.44, 5.44, 2.43, 3.15, paint.panel, 0.022);
        for i in 1..12 {
            on_side(
                b,
                side,
                -5.44 + i as f32 * 0.907 - 0.008,
                -5.44 + i as f32 * 0.907 + 0.008,
                2.43,
                3.15,
                paint.panel.darkened(0.35),
                0.026,
            );
        }
    } else {
        let porthole = 2.88;
        let wall = shape_at(porthole).width;
        for along in [-4.73, -3.36, 3.36, 4.73] {
            b.cylinder(
                at(side * (wall - 0.05), porthole, along),
                at(side * (wall + 0.035), porthole, along),
                0.31,
                20,
                BLACK,
            );
            b.tipped_cylinder(
                at(side * wall, porthole, along),
                at(side * (wall + 0.045), porthole, along),
                0.27,
                20,
                BLACK,
                GLASS,
                false,
            );
        }
    }
    // Access hatch in the lower wall.
    on_side(b, side, -0.82, 0.82, 1.23, 1.66, paint.room.at(LAMP_BAND_TOP).darkened(0.35), 0.016);
    on_side(b, side, -0.80, 0.80, 1.25, LAMP_BAND_TOP, paint.room.at(BODY_BOTTOM), 0.022);
    on_side(b, side, -0.80, 0.80, LAMP_BAND_TOP, 1.64, paint.room.at(LAMP_BAND_TOP), 0.022);
    // Windows in the bevel of the roof.
    if has_panel {
        for along in [-4.72, -3.27, 3.27, 4.72] {
            on_side(b, side, along - 0.49, along + 0.49, 3.42, 3.56, paint.roof.darkened(0.35), 0.01);
            on_side(b, side, along - 0.45, along + 0.45, 3.44, 3.56, paint.roof.lightened(0.12), 0.016);
        }
    }
    for end in [-1.0, 1.0] {
        let patch = |b: &mut ModelBuilder, from: f32, to: f32, bottom: f32, top: f32, color: Color, proud: f32| {
            on_side(b, side, f32::min(from * end, to * end), f32::max(from * end, to * end), bottom, top, color, proud)
        };
        for height in steps(1.36, 0.115, 2.42) {
            let length = shape_at(height).length - 0.1;
            rib(b, f32::min(6.88 * end, length * end), f32::max(6.88 * end, length * end), height, &paint.cab);
        }
        // The door is drawn by the gap around it. The wall bends in the middle of it.
        let gap = paint.cab.at(WAIST).darkened(0.55);
        patch(b, 6.05, 6.09, 1.34, WAIST, gap, 0.01);
        patch(b, 6.05, 6.09, WAIST, 3.33, gap, 0.01);
        patch(b, 6.76, 6.80, 1.34, WAIST, gap, 0.01);
        patch(b, 6.76, 6.80, WAIST, 3.33, gap, 0.01);
        patch(b, 6.05, 6.80, 3.30, 3.33, gap, 0.01);
        patch(b, 6.05, 6.80, 1.34, 1.37, gap, 0.01);
        patch(b, 6.20, 6.68, 2.60, 3.25, BLACK, 0.018);
        patch(b, 6.23, 6.65, 2.63, 3.22, GLASS, 0.024);
        patch(b, 6.24, 6.60, 1.40, 1.50, BLACK, 0.018);
        for along in [6.01, 6.84] {
            let low = shape_at(1.40).width + 0.06;
            let middle = shape_at(WAIST).width + 0.06;
            let high = shape_at(3.3).width + 0.06;
            b.bar(at(side * low, 1.40, along * end), at(side * middle, WAIST, along * end), 0.03, BRIGHT);
            b.bar(at(side * middle, WAIST, along * end), at(side * high, 3.3, along * end), 0.03, BRIGHT);
        }
        // Driver's side window.
        patch(b, 7.00, 7.46, 2.55, 3.25, BLACK, 0.01);
        patch(b, 7.04, 7.42, 2.59, 3.21, GLASS, 0.018);
    }
}

fn add_roof(b: &mut ModelBuilder, paint: &Paint) {
    // The raised hatch with the cooling louvres.
    let eave_width = 1.385;
    let eave = 3.40;
    let ridge_width = 0.84;
    let ridge = 4.01;
    b.face(
        [
            at(-ridge_width, ridge, -HATCH_END),
            at(ridge_width, ridge, -HATCH_END),
            at(ridge_width, ridge, HATCH_END),
            at(-ridge_width, ridge, HATCH_END),
        ],
        Vec3::Y,
        paint.roof,
    );
    for way in [-1.0, 1.0] {
        b.face(
            [
                at(-eave_width, eave, HATCH_END * way),
                at(eave_width, eave, HATCH_END * way),
                at(ridge_width, ridge, HATCH_END * way),
                at(-ridge_width, ridge, HATCH_END * way),
            ],
            at(0.0, 0.0, way),
            paint.roof,
        );
        let lift = at(way * 0.747, 0.665, 0.0);
        let on_hatch = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, high: f32, color: Color, proud: f32| {
            let point = |up: f32, along: f32| {
                at(way * lerp(eave_width, ridge_width, up), lerp(eave, ridge, up), along) + lift * proud
            };
            b.face([point(low, from), point(low, to), point(high, to), point(high, from)], lift, color);
        };
        on_hatch(b, -HATCH_END, HATCH_END, 0.0, 1.0, paint.hatch, 0.02);
        for along in [-1.38, -0.53, 0.53, 1.38] {
            on_hatch(b, along - 0.39, along + 0.39, 0.12, 0.92, BLACK, 0.03);
            for slat in 1..7 {
                on_hatch(
                    b,
                    along - 0.39,
                    along + 0.39,
                    0.12 + slat as f32 * 0.114 - 0.014,
                    0.12 + slat as f32 * 0.114 + 0.014,
                    STEEL,
                    0.04,
                );
            }
        }
    }
    for end in [-1.0, 1.0] {
        // Resistor box on the slope over the cab, with the horns behind it.
        b.block(at(0.0, 3.79, 6.35 * end), vec3(1.25, 0.36, 1.2), paint.roof.darkened(0.3));
        b.block(at(0.0, 3.82, 6.96 * end), vec3(1.17, 0.24, 0.03), BLACK);
        for i in 0..4 {
            b.block(at(0.0, 3.73 + i as f32 * 0.06, 6.98 * end), vec3(1.17, 0.018, 0.03), STEEL);
        }
        for along in [0.40, 0.62] {
            b.tipped_cylinder(
                at(-along * end, 4.02, 5.45 * end),
                at(-along * end, 4.02, 5.75 * end),
                0.085,
                12,
                STEEL,
                BLACK,
                false,
            );
        }
        // Insulators carry the conductor between the pantographs.
        for along in [2.2, 3.1] {
            b.cylinder(at(0.35, ROOF_TOP, along * end), at(0.35, 4.16, along * end), 0.075, 8, INSULATOR);
            b.cylinder(at(-0.45, ROOF_TOP, along * end), at(-0.45, 4.08, along * end), 0.09, 8, INSULATOR);
        }
        b.bar(at(0.35, 4.18, 0.0), at(0.35, 4.18, 3.8 * end), 0.04, STEEL);
    }
    // Main switch.
    b.block(at(-0.45, 4.14, 2.65), vec3(0.24, 0.16, 1.1), STEEL);
    b.cylinder(at(-0.1, 4.0, -2.6), at(-0.1, 4.0, -2.25), 0.12, 12, PLATE);
}

fn build_pantograph(b: &mut ModelBuilder, raised: bool, end: f32) {
    let metal = Color::srgb(0.36, 0.33, 0.31);
    // Folded it stays within the locomotive's 4.625 m, raised it touches the wire.
    let head_height = if raised { WIRE_HEIGHT - RAIL_TOP - 0.03 } else { 4.60 };
    let base_height = 4.12;
    let lower_arm = 1.70;
    let upper_arm = 1.90;
    let hinge = 4.0;
    let foundation = 4.25;
    // The knee points to the end of the locomotive, over the cab.
    let foot = at(0.0, base_height, hinge * end);
    let mut knee = at(0.0, 4.36, (hinge + 1.65) * end);
    let mut head = at(0.0, head_height, (hinge - 0.2) * end);
    if raised {
        let rise = head_height - base_height;
        let along = (lower_arm * lower_arm - upper_arm * upper_arm + rise * rise) / (2.0 * rise);
        let aside = f32::sqrt(f32::max(0.0, lower_arm * lower_arm - along * along));
        knee = at(0.0, base_height + along, (hinge + aside) * end);
        head = at(0.0, head_height, hinge * end);
    }
    for side in [-1.0, 1.0] {
        for along in [-0.47, 0.47] {
            b.cylinder(
                at(side * 0.5, ROOF_TOP, foundation * end + along),
                at(side * 0.5, 4.08, foundation * end + along),
                0.07,
                8,
                INSULATOR,
            );
        }
        b.bar(
            at(side * 0.5, 4.10, foundation * end - 0.65),
            at(side * 0.5, 4.10, foundation * end + 0.65),
            0.06,
            metal,
        );
        // The upper arm is a narrow fork.
        b.bar(knee + vec3(side * 0.08, 0.0, 0.0), head + vec3(side * 0.32, -0.05, 0.0), 0.04, metal);
    }
    for along in [-0.55, 0.0, 0.55] {
        b.bar(at(-0.5, 4.10, foundation * end + along), at(0.5, 4.10, foundation * end + along), 0.06, metal);
    }
    b.bar(foot, knee, 0.11, metal);
    for along in [-0.14, 0.14] {
        let strip = head + at(0.0, 0.0, along);
        b.bar(strip + vec3(-0.55, 0.0, 0.0), strip + vec3(0.55, 0.0, 0.0), 0.045, BLACK);
        for side in [-1.0, 1.0] {
            b.bar(strip + vec3(side * 0.55, 0.0, 0.0), strip + vec3(side * 0.88, -0.24, 0.0), 0.035, metal);
        }
    }
}

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        b.block(at(side * 1.08, 0.80, 0.0), vec3(0.16, 0.24, 4.5), UNDERFRAME);
        b.block(at(side * 1.10, 0.60, 0.0), vec3(0.18, 0.24, 1.3), UNDERFRAME);
        // Springs carrying the body.
        for along in [-0.4, 0.4] {
            b.cylinder(at(side * 1.12, 0.70, along), at(side * 1.12, 1.0, along), 0.14, 10, STEEL);
        }
        for axle in [-1.0, 1.0] {
            let along = axle * AXLE_SPACING / 2.0;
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
                WHEEL_RADIUS - 0.09,
                24,
                UNDERFRAME,
            );
            b.cylinder(
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                at(side * 1.02, WHEEL_RADIUS, along),
                0.14,
                12,
                STEEL,
            );
            b.block(at(side * 1.12, WHEEL_RADIUS, along), vec3(0.2, 0.36, 0.42), BLACK);
            for spring in [-0.33, 0.33] {
                b.cylinder(
                    at(side * 1.10, 0.52, along + spring),
                    at(side * 1.10, 0.72, along + spring),
                    0.09,
                    8,
                    STEEL,
                );
            }
        }
    }
    for axle in [-1.0, 1.0] {
        let along = axle * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.09, 12, STEEL);
        b.block(at(0.0, 0.62, along - axle * 0.55), vec3(1.2, 0.6, 0.75), UNDERFRAME);
    }
    b.block(at(0.0, 0.75, 0.0), vec3(2.1, 0.25, 0.6), UNDERFRAME);
}

fn add_text(b: &mut ModelBuilder, paint: &Paint) {
    for way in [-1.0, 1.0] {
        let end = at(0.0, 1.40, (shape_at(1.40).length + 0.045) * way);
        b.write(facing(end, ahead(way)), paint.number, 0.21, paint.end_number.unwrap_or(Color::WHITE), Style::USUAL);
        b.write(facing(at(way * 1.43, 1.02, -way * 1.4), aside(way)), paint.number, 0.17, Color::WHITE, Style::USUAL);
    }
    (paint.lettering)(b);
}

fn add_regio_jet_lettering(b: &mut ModelBuilder) {
    const RED: Color = Color::srgb(0.80, 0.13, 0.15);
    const BLUE: Color = Color::srgb(0.13, 0.20, 0.52);
    const SLANTED: Style = Style { width: 1.0, slant: 0.2, weight: Weight::Heavy, align: Align::Middle };
    // Read from left to right, whichever side one stands on.
    let mut add = |joint: Vec3, turn: f32, height: f32| {
        b.write(facing(joint, turn), "|| REGIO", height, RED, SLANTED.right());
        b.write(facing(joint, turn), "JET", height, BLUE, SLANTED.left());
    };
    for way in [-1.0, 1.0] {
        add(at(way * (shape_at(1.85).width + 0.05), 1.80, -way * 2.1), aside(way), 0.73);
        add(at(-0.12 * way, 1.90, (shape_at(1.90).length + 0.05) * way), ahead(way), 0.24);
    }
}

/// A black logo on the cream band of the ends and sides.
fn add_pershing_lettering(b: &mut ModelBuilder) {
    let outline = shape_at(1.90);
    for way in [-1.0, 1.0] {
        let end = facing(at(0.0, 1.90, (outline.length + 0.05) * way), ahead(way));
        b.picture(end, Picture::CeskeDrahy, 0.50, BLACK);
        let side = facing(at(way * (outline.width + 0.05), 1.90, -way * 3.2), aside(way));
        b.picture(side, Picture::CeskeDrahy, 0.50, BLACK);
    }
}

/// The logo on the ends, and with the name on the sides, where 362 057 has them.
fn add_ceske_drahy_lettering(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.8).left();
    for way in [-1.0, 1.0] {
        let end = facing(at(0.0, 1.92, (shape_at(1.92).length + 0.05) * way), ahead(way));
        b.picture(end, Picture::CeskeDrahy, 0.56, Color::WHITE);
        let wall = shape_at(2.0).width + 0.05;
        let on_wall = |up: f32, along: f32| facing(at(way * wall, up, -way * along), aside(way));
        b.picture(on_wall(2.02, 4.35), Picture::CeskeDrahy, 0.62, Color::WHITE);
        b.write(on_wall(2.03, 4.02), "České dráhy", 0.32, Color::WHITE, NARROW);
        b.write(on_wall(1.82, 4.0), "Národní dopravce", 0.12, Color::WHITE, NARROW);
    }
}
