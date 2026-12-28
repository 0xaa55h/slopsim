//! Flat wagon Rmms of ELZEL with stanchions that fold down along the side, empty or with logs. Heights are above the rail
//! top. 14.60 m over buffers, pivots 9 m apart and 12.6 m to load are its lettering; the rest is measured on a
//! photograph of 33 54 3959 009-2, with the four axles as the scale.

use crate::lettering::Style;
use crate::model_builder::{ModelBuilder, at, facing, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{LoadModel, VehicleModel, aside, between};
use bevy::color::Color;
use glam::{Affine3A, Quat, vec2, vec3};
use sim::random::SeededRandom;
use std::f32::consts::FRAC_PI_2;

use super::freight_parts::{BOGIE, add_brake_gear, add_end_gear, add_hand_wheel, add_hook};

const LENGTH: f32 = 14.60;
const HALF_FRAME: f32 = 6.68;
const HALF_DECK: f32 = 6.30;
const HALF_WIDTH: f32 = 1.40;
const DECK_TOP: f32 = 1.27;
const FRAME_BOTTOM: f32 = 0.88;
const STANCHION_LENGTH: f32 = 1.60;
/// Stanchions turn around a bolt this high.
const BOLT_HEIGHT: f32 = 1.09;
const BOLTS: [f32; 3] = [0.35, 2.55, 4.75];
const BLACK: Color = Color::srgb(0.115, 0.115, 0.125);
const LID: Color = Color::srgb(0.17, 0.17, 0.18);
const BLUE: Color = Color::srgb_u8(0x2f, 0x7c, 0xba);
const WOOD: Color = Color::srgb_u8(0x83, 0x72, 0x5c);
const BARK: Color = Color::srgb_u8(0x5a, 0x48, 0x39);
const CUT: Color = Color::srgb_u8(0xc9, 0xa7, 0x74);
const YELLOW: Color = Color::srgb(0.93, 0.69, 0.09);
const WHITE: Color = Color::srgb(0.90, 0.91, 0.92);
pub fn build() -> VehicleModel {
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    // Two are up on the left without a load, as on the photograph.
    let empty = ModelBuilder::make(|b| add_stanchions(b, |end, along| end < 0.0 && along > 1.0));
    let full = ModelBuilder::make(|b| {
        add_stanchions(b, |_, _| true);
        add_logs(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: Some(LoadModel { empty, full }) }
}

fn build_body(b: &mut ModelBuilder) {
    // Planks across, no two neighbours alike.
    const PLANKS: i32 = 42;
    const PITCH: f32 = 2.0 * HALF_DECK / PLANKS as f32;
    for i in 0..PLANKS {
        let place = at(0.0, DECK_TOP - 0.03, (i as f32 + 0.5) * PITCH - HALF_DECK);
        let color = WOOD.darkened((i * 7 % 5) as f32 * 0.045);
        b.block(place, vec3(2.0 * HALF_WIDTH - 0.10, 0.06, PITCH - 0.015), color);
    }
    b.block(at(0.0, 1.16, 0.0), vec3(2.0 * HALF_WIDTH - 0.12, 0.10, 2.0 * HALF_DECK), BLACK);
    b.block(at(0.0, 1.00, 0.0), vec3(0.7, 0.34, 2.0 * HALF_FRAME - 0.2), BLACK);
    for i in -4..=4 {
        b.block(at(0.0, 1.05, i as f32 * 1.35), vec3(2.7, 0.18, 0.10), BLACK);
    }
    for side in [-1.0, 1.0] {
        add_side(b, side);
    }
    for end in [-1.0, 1.0] {
        // The flap of the end lies flat and carries the load over the buffers.
        let flap = Affine3A::from_rotation_translation(
            Quat::from_rotation_x(end * 0.06),
            at(0.0, DECK_TOP - 0.005, end * 6.52),
        );
        b.block_at(flap, vec3(2.62, 0.05, 0.44), BLUE);
        for along in [-1.05, -0.35, 0.35, 1.05] {
            b.block(at(along, DECK_TOP - 0.09, end * 6.50), vec3(0.08, 0.14, 0.38), BLUE.darkened(0.15));
        }
        add_end_gear(b, end, HALF_FRAME, LENGTH / 2.0, BLACK);
    }
    add_brake_gear(b);
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    let beam =
        |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, (back, front): (f32, f32), color: Color| {
            b.block_at(moved(wall, x, y, (back + front) / 2.0), vec3(width, height, front - back), color);
        };
    // Sole bar: a channel, open outwards.
    beam(
        b,
        0.0,
        (FRAME_BOTTOM + DECK_TOP) / 2.0,
        2.0 * HALF_FRAME,
        DECK_TOP - FRAME_BOTTOM - 0.02,
        (-0.10, -0.04),
        BLACK,
    );
    beam(b, 0.0, DECK_TOP - 0.03, 2.0 * HALF_FRAME, 0.06, (-0.05, 0.02), LID);
    beam(b, 0.0, FRAME_BOTTOM + 0.02, 2.0 * HALF_FRAME, 0.04, (-0.10, 0.02), LID);
    for end in [-1.0, 1.0] {
        for along in BOLTS {
            beam(b, end * along, BOLT_HEIGHT, 0.24, 0.30, (-0.04, 0.025), LID);
        }
        // Levers that lock them.
        for along in [1.15, 3.35, 5.55] {
            b.slab_at(wall, &rounded_rect(0.035, vec2(end * along, 0.93), vec2(0.075, 0.20)), 0.0, 0.05, YELLOW, true);
        }
        add_hook(b, wall, end * 4.5, 0.80);
    }
    // The board with the number and the small ones beside it hang from the frame.
    beam(b, 0.95, 0.64, 1.24, 0.46, (-0.06, -0.03), BLACK);
    for along in [0.45, 1.45] {
        beam(b, along, 0.87, 0.05, 0.10, (-0.08, -0.05), LID);
    }
    beam(b, -1.75, 0.66, 0.42, 0.42, (-0.06, -0.03), BLACK);
    beam(b, -2.75, 0.70, 0.75, 0.20, (-0.06, -0.03), WHITE);
    for (along, color) in
        [(-3.02, Color::srgb(0.78, 0.12, 0.12)), (-2.75, YELLOW), (-2.48, Color::srgb(0.78, 0.12, 0.12))]
    {
        b.bar(
            wall.transform_point3(vec3(along, 0.76, 0.0)),
            wall.transform_point3(vec3(along + 0.08, 0.62, 0.0)),
            0.05,
            color,
        );
    }
    beam(b, 0.55, 0.95, 0.30, 0.09, (-0.05, -0.03), WHITE);
    add_hand_wheel(b, wall, 2.05, 0.62, 0.02);
}

/// Those that are not up lie towards the ends.
fn add_stanchions(b: &mut ModelBuilder, is_up: fn(f32, f32) -> bool) {
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        for end in [-1.0, 1.0] {
            for along in BOLTS {
                let turn = if is_up(end, along) { 0.0 } else { -end * FRAC_PI_2 };
                add_stanchion(b, wall, end * along, turn);
            }
        }
    }
}

/// Two stacks of logs, each held by three pairs of stanchions.
fn add_logs(b: &mut ModelBuilder) {
    const RADIUS: f32 = 0.165;
    const PITCH: f32 = 0.345;
    const BEARER: f32 = 0.12;
    let mut random = SeededRandom::new(50);
    for end in [-1.0, 1.0] {
        for along in [0.75, 2.95, 5.15] {
            let place = at(0.0, DECK_TOP + BEARER / 2.0, end * along);
            b.block(place, vec3(2.0 * HALF_WIDTH - 0.2, BEARER, 0.14), WOOD.darkened(0.3));
        }
        // Every row lies in the hollows of the one below. The upper ones are held by no stanchion and get narrower.
        for (row, count) in [8, 7, 8, 7, 6, 5].into_iter().enumerate() {
            let up = DECK_TOP + BEARER + RADIUS + row as f32 * PITCH * 0.866;
            for i in 0..count {
                let right = (i as f32 - (count - 1) as f32 / 2.0) * PITCH;
                let radius = RADIUS * between(&mut random, 0.88, 1.0);
                let [inner, outer] = [between(&mut random, 0.12, 0.30), between(&mut random, 5.95, 6.22)];
                let bark = BARK.lightened(between(&mut random, 0.0, 0.10));
                let [from, to] = [inner, outer].map(|z| at(right, up, end * z));
                let cut = CUT.darkened(between(&mut random, 0.0, 0.12));
                b.tipped_cylinder(from, to, radius, 8, bark, cut, false);
            }
        }
    }
}

/// A tapered post with an eye at its tip, turned around its bolt.
fn add_stanchion(b: &mut ModelBuilder, wall: Affine3A, along: f32, turn: f32) {
    let place = moved(wall, along, BOLT_HEIGHT, 0.0) * Affine3A::from_rotation_z(turn);
    b.slab_at(
        place,
        &[
            vec2(-0.075, -0.13),
            vec2(0.075, -0.13),
            vec2(0.075, 0.35),
            vec2(0.035, STANCHION_LENGTH),
            vec2(-0.035, STANCHION_LENGTH),
            vec2(-0.075, 0.35),
        ],
        0.03,
        0.10,
        BLUE,
        true,
    );
    b.cylinder(
        place.transform_point3(vec3(0.0, 0.0, 0.02)),
        place.transform_point3(vec3(0.0, 0.0, 0.125)),
        0.045,
        10,
        BLUE.darkened(0.25),
    );
    b.bar(
        place.transform_point3(vec3(0.0, STANCHION_LENGTH, 0.065)),
        place.transform_point3(vec3(0.0, STANCHION_LENGTH + 0.07, 0.065)),
        0.03,
        BLUE,
    );
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.88);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        let write = |b: &mut ModelBuilder, text: &str, x: f32, y: f32, height: f32, proud: f32| {
            b.write(facing(wall.transform_point3(vec3(x, y, proud)), aside(side)), text, height, WHITE, NARROW.left())
        };
        write(b, "33  54  3959 009-2", 0.38, 0.73, 0.125, -0.022);
        write(b, "RIV  CZ-ELZEL  Rmms", 0.38, 0.55, 0.125, -0.022);
        for (text, x, y, height) in [
            ("R 150 m", -6.45, 1.10, 0.09),
            ("33 54 3959 009-2", -5.95, 1.10, 0.08),
            ("|← 14,60 m →|", -4.20, 1.12, 0.08),
            ("12,6 m", -3.40, 1.12, 0.08),
            ("A  B  C\n120  0,0 t", -1.98, 0.66, 0.08),
            ("20 260 kg\n24,0 t", 2.00, 1.08, 0.07),
            ("|← 9,00 m →|", 3.55, 0.97, 0.08),
        ] {
            write(b, text, x, y, height, if y < 0.8 { -0.022 } else { -0.032 });
        }
    }
}
