//! Siemens Vectron MS for 230 km/h, class 384 of České dráhy. Heights are above the rail top. From the
//! maker's data sheet: 18.98 m over buffers, 3.012 m wide over the handrails, 4.248 m high with pantographs
//! down, pivots 9.5 m and bogie axles 3 m apart, wheels of 1.25 m. The rest is measured on photographs: the
//! side on 384 022, the end on 384 023, with the pivots and the buffers as the scale.

use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use crate::vehicles::{VehicleModel, steps};
use bevy::color::Color;
use glam::{Vec2, Vec3, vec2, vec3};
use sim::math::lerp;
use std::sync::LazyLock;

mod livery;
mod shell;

pub use livery::Livery;

use self::shell::{
    KNOTS, MIDDLE, NARROWING, SHAPE, fill, level_at, on_end, panel_on_end, patch_end, place_across, place_along, shell,
};
use super::Pantograph;
use livery::Paint;
use sim::tracks::{RAIL_TOP, WIRE_HEIGHT};

/// Half the width between the walls.
const WALL: f32 = 1.47;

const AXLE_SPACING: f32 = 3.0;
const WHEEL_RADIUS: f32 = 0.625;
const WHEEL_CENTRE: f32 = 0.75;
const FRAME_BOTTOM: f32 = 0.99;
const FRAME_TOP: f32 = 1.41;
pub(super) const WALL_TOP: f32 = 3.30;
const ROOF_TOP: f32 = 3.80;
const DECK_TOP: f32 = 3.70;
/// Between the cabs, where the roof is grey and lower.
const ROOM_END: f32 = 6.05;
/// From here on the cab gets narrower.
const CAB_SEAM: f32 = 8.12;
/// The blue mask on the end reaches up to here, the windscreen begins above it.
const MASK_TOP: f32 = 2.33;
const GLASS_BOTTOM: f32 = 2.50;
const GLASS_TOP: f32 = 3.42;
const LAMP_SIDE: f32 = 1.02;
/// On the cab their paint also covers the top of the frame.
const CAB_BOTTOM: f32 = 1.28;
const WHITE: Color = Color::srgb_u8(0xe4, 0xe6, 0xe9);
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const FRAME: Color = Color::srgb(0.27, 0.27, 0.27);
const UNDERFRAME: Color = Color::srgb(0.20, 0.20, 0.20);
const ROOF: Color = Color::srgb(0.25, 0.27, 0.30);
const STEEL: Color = Color::srgb(0.46, 0.46, 0.46);
const BRIGHT: Color = Color::srgb(0.66, 0.68, 0.70);
const RAIL: Color = Color::srgb(0.78, 0.79, 0.81);
const GLASS: Color = Color::srgb(0.20, 0.28, 0.32);
const YELLOW: Color = Color::srgb(0.95, 0.68, 0.10);
const RED: Color = Color::srgb(0.80, 0.08, 0.09);
const COPPER: Color = Color::srgb(0.60, 0.38, 0.27);
const INSULATOR: Color = Color::srgb(0.36, 0.36, 0.37);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const TAIL_LIT: Color = Color::srgb(0.95, 0.10, 0.08);
const UNLIT: Color = Color::srgb(0.55, 0.57, 0.58);
const TAIL_UNLIT: Color = Color::srgb(0.38, 0.16, 0.15);

/// Half width and half length of the body at a height.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    let level = shell::level_at(height);
    (level.width, level.length)
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));
    let paint = livery.paint();
    let body = ModelBuilder::make(|b| {
        build_body(b, &paint);
        (paint.lettering)(b);
    });
    let rear = |is_raised| ModelBuilder::make(|b| add_pantograph(b, -OUTER_HINGE, -1.0, is_raised));
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: Some(Pantograph { lowered: rear(false), raised: rear(true) }),
        load: None,
    }
}

fn build_body(b: &mut ModelBuilder, paint: &Paint) {
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            fill(b, (side, end), (FRAME_BOTTOM, FRAME_TOP), |_| (0.0, MIDDLE), FRAME, 0.0, 1.0);
            fill(b, (side, end), (FRAME_TOP, WALL_TOP), |_| (0.0, MIDDLE), paint.shell, 0.0, 1.0);
            fill(b, (side, end), (WALL_TOP, ROOF_TOP), |_| (ROOM_END, MIDDLE), paint.shell, 0.0, 1.0);
            if let Some(skirt) = paint.skirt {
                fill(b, (side, end), (CAB_BOTTOM, FRAME_TOP), |_| (NARROWING, MIDDLE), skirt, 0.004, 1.0);
            }
            // The top of the roof over the cab, and its back wall above the lower roof behind it.
            for knots in KNOTS.windows(2) {
                let [near, far] = [knots[0].max(ROOM_END), knots[1]].map(|k| shell(side, end, ROOF_TOP, k, 0.0));
                b.face([near.with_x(0.0), near, far, far.with_x(0.0)], Vec3::Y, paint.shell);
            }
            for (low, high) in SHAPE.iter().zip(&SHAPE[1..]).filter(|(low, _)| low.height >= WALL_TOP) {
                b.face(
                    [
                        at(0.0, low.height, end * ROOM_END),
                        at(side * low.width, low.height, end * ROOM_END),
                        at(side * high.width, high.height, end * ROOM_END),
                        at(0.0, high.height, end * ROOM_END),
                    ],
                    at(0.0, 0.0, -end),
                    BLACK,
                );
            }
        }
    }
    for side in [-1.0, 1.0] {
        add_side(b, side, paint);
    }
    for end in [-1.0, 1.0] {
        add_end(b, end, paint);
    }
    add_roof(b);
    add_underframe(b);
}

fn add_side(b: &mut ModelBuilder, side: f32, paint: &Paint) {
    (paint.bands)(b, side);
    for end in [side, -side] {
        // The half with the stripes comes first.
        let half = usize::from(end != side);
        // Seams of the cab, and where the wall of the machine room begins.
        fill(
            b,
            (side, end),
            (FRAME_TOP - 0.05, ROOF_TOP),
            |_| (NARROWING - 0.015, NARROWING + 0.015),
            BLACK,
            0.007,
            1.0,
        );
        fill(
            b,
            (side, end),
            (FRAME_TOP, WALL_TOP),
            |_| (ROOM_END - 0.012, ROOM_END + 0.012),
            paint.room_edge[half],
            0.007,
            1.0,
        );
        add_door(b, side, end, paint, half);
    }
}

fn add_door(b: &mut ModelBuilder, side: f32, end: f32, paint: &Paint, half: usize) {
    let wall = side_wall(side, WALL);
    // To the right of someone looking at the side.
    let way = side * end;
    let patch = |b: &mut ModelBuilder,
                 along: f32,
                 height: f32,
                 width: f32,
                 tall: f32,
                 radius: f32,
                 proud: f32,
                 color: Color| {
        b.slab_at(wall, &rounded_rect(radius, vec2(way * along, height), vec2(width, tall)), 0.0, proud, color, false)
    };
    let door = 6.93;
    let half_width = 0.33;
    let bottom = 1.57;
    let top = 3.24;
    let gap = paint.gap[half];
    for edge in [-1.0, 1.0] {
        patch(b, door + edge * half_width, (bottom + top) / 2.0, 0.016, top - bottom, 0.004, 0.009, gap);
    }
    for height in [bottom, top] {
        patch(b, door, height, 2.0 * half_width, 0.016, 0.004, 0.009, gap);
    }
    patch(b, door, 2.825, 0.46, 0.66, 0.06, 0.012, BLACK);
    patch(b, door, 2.825, 0.40, 0.60, 0.04, 0.016, GLASS);
    // Handle with the bow below it.
    patch(b, door - 0.20, 1.78, 0.20, 0.03, 0.01, 0.04, STEEL);
    patch(b, door + 0.02, 1.64, 0.32, 0.025, 0.01, 0.04, STEEL);
    patch(b, door + 0.20, 1.74, 0.025, 0.20, 0.01, 0.04, STEEL);
    for edge in [-1.0, 1.0] {
        let rail = way * (door + edge * 0.385);
        b.bar(
            wall.transform_point3(vec3(rail, 1.12, 0.025)),
            wall.transform_point3(vec3(rail, 2.90, 0.025)),
            0.034,
            paint.door_rail[half],
        );
    }
    // The camera that replaces a mirror.
    b.tipped_cylinder(
        wall.transform_point3(vec3(way * 6.28, 3.08, -0.02)),
        wall.transform_point3(vec3(way * 6.28, 3.08, 0.07)),
        0.075,
        14,
        WHITE.darkened(0.06),
        WHITE,
        false,
    );
    patch(b, 6.28, 2.97, 0.10, 0.12, 0.01, 0.03, WHITE.darkened(0.06));
    // Step in the frame, ladder below it.
    patch(b, door, 1.23, 0.34, 0.19, 0.03, 0.008, BLACK);
    patch(b, door, 1.14, 0.32, 0.03, 0.005, 0.02, BRIGHT);
    for step in [0.56, 0.86] {
        b.block_at(moved(wall, way * door, step, -0.09), vec3(0.34, 0.035, 0.20), STEEL);
    }
    for edge in [-1.0, 1.0] {
        b.bar(
            wall.transform_point3(vec3(way * (door + edge * 0.18), 0.52, -0.02)),
            wall.transform_point3(vec3(way * (door + edge * 0.18), 1.08, -0.02)),
            0.035,
            FRAME,
        );
    }
    // Sockets of the body in the frame.
    for spot in [2.05, 7.62] {
        patch(b, spot, 1.26, 0.26, 0.13, 0.06, 0.006, BLACK);
        b.cylinder(
            wall.transform_point3(vec3(way * spot, 1.26, 0.0)),
            wall.transform_point3(vec3(way * spot, 1.26, 0.02)),
            0.055,
            12,
            BRIGHT,
        );
    }
    // The rail on the corner of the end, white, beside the lamp.
    let rail = |along: f32, height: f32| shell(side, end, height, place_along(height, along), 0.05);
    b.bar(rail(8.75, 1.50), rail(8.86, 2.32), 0.035, WHITE);
    for (along, height) in [(8.75, 1.50), (8.86, 2.32)] {
        b.bar(rail(along, height), shell(side, end, height, place_along(height, along), -0.02), 0.03, WHITE);
    }
}

fn add_end(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    // The blue mask, a V between the white slats of the grilles, in one lid with a dark joint around it.
    patch_end(
        b,
        end,
        [vec2(-LAMP_SIDE, FRAME_TOP), vec2(LAMP_SIDE, FRAME_TOP), vec2(1.055, MASK_TOP), vec2(-1.055, MASK_TOP)],
        paint.mask,
        0.005,
        8,
    );
    panel_on_end(b, end, (-1.04, 1.04), (2.265, 2.28), BLACK, 0.009);
    for side in [-1.0, 1.0] {
        // Points are given for the right half and mirrored for the left one.
        let patch = |b: &mut ModelBuilder, corners: [Vec2; 4], color: Color, proud: f32| {
            let mirror = |corner: Vec2| vec2(-corner.x, corner.y);
            let [low_near, low_far, high_far, high_near] = corners;
            let mirrored = [low_far, low_near, high_near, high_far].map(mirror);
            patch_end(b, end, if side > 0.0 { corners } else { mirrored }, color, proud, 4);
        };
        let inner_low = vec2(0.14, FRAME_TOP - 0.03);
        let outer_low = vec2(0.955, FRAME_TOP - 0.03);
        let inner_high = vec2(0.285, 1.915);
        let outer_high = vec2(1.005, 1.975);
        patch(b, [inner_low, outer_low, outer_high, inner_high], BLACK, 0.009);
        patch(
            b,
            [vec2(0.965, FRAME_TOP - 0.03), vec2(0.98, FRAME_TOP - 0.03), vec2(1.045, 2.28), vec2(1.03, 2.28)],
            BLACK,
            0.009,
        );
        for (from, to) in [(0.0, 0.185), (0.25, 0.46), (0.535, 0.74), (0.81, 0.95)] {
            patch(
                b,
                [
                    inner_low.lerp(inner_high, from),
                    outer_low.lerp(outer_high, from),
                    outer_low.lerp(outer_high, to),
                    inner_low.lerp(inner_high, to),
                ],
                WHITE,
                0.022,
            );
        }
        for along in [0.32, 0.96] {
            patch(
                b,
                [
                    vec2(along - 0.022, 2.19),
                    vec2(along + 0.022, 2.19),
                    vec2(along + 0.022, 2.255),
                    vec2(along - 0.022, 2.255),
                ],
                WHITE,
                0.012,
            );
        }
        // The lamp wraps around the corner: headlight above, tail light below.
        fill(
            b,
            (side, end),
            (1.49, 2.10),
            |h| {
                (
                    place_along(h, level_at(h).length - 0.17),
                    place_across(h, if h < 2.01 { LAMP_SIDE - 0.015 } else { 1.10 }),
                )
            },
            BLACK,
            0.012,
            0.09,
        );
        fill(
            b,
            (side, end),
            (1.54, 2.04),
            |h| {
                (
                    place_along(h, level_at(h).length - 0.13),
                    place_across(h, if h < 1.97 { LAMP_SIDE + 0.02 } else { 1.12 }),
                )
            },
            BRIGHT,
            0.018,
            0.09,
        );
        for (height, radius, is_tail) in [(1.85, 0.085, false), (1.665, 0.09, true)] {
            let is_lit = is_tail == (end < 0.0);
            let colour =
                if is_tail { if is_lit { TAIL_LIT } else { TAIL_UNLIT } } else { if is_lit { LIT } else { UNLIT } };
            let centre = on_end(end, side * 1.13, height, 0.0);
            let outward = at(side * 0.35, 0.0, end).normalize();
            b.tipped_cylinder(centre - outward * 0.05, centre + outward * 0.04, radius, 16, BLACK, colour, is_lit);
        }
        // Two panes in one dark frame.
        let pane = |inner: f32, outer: f32| if side > 0.0 { (inner, outer) } else { (-outer, -inner) };
        panel_on_end(b, end, pane(0.0, 1.055), (GLASS_BOTTOM, GLASS_TOP), BLACK, 0.006);
        panel_on_end(b, end, pane(0.04, 1.0), (2.55, 3.37), GLASS, 0.012);
        // Wiper: two arms and an upright blade by the middle.
        for apart in [0.0, 0.06] {
            b.bar(
                on_end(end, side * (0.49 + apart), 2.37, 0.06),
                on_end(end, side * (0.06 + apart), 2.96, 0.05),
                0.02,
                BLACK,
            );
        }
        b.bar(on_end(end, side * 0.065, 2.60, 0.035), on_end(end, side * 0.065, 3.28, 0.035), 0.022, BLACK);
        b.block(on_end(end, side * 0.33, 2.41, 0.03), vec3(0.075, 0.13, 0.09), BLACK);
        // Handrails under the windscreen.
        for (from, to) in [(0.02, 0.22), (0.62, 1.02)] {
            b.bar(
                on_end(end, side * from, 2.42, 0.05),
                on_end(end, side * to, 2.42, 0.05),
                0.028,
                paint.windscreen_rail,
            );
        }
        // Buffers with wide plates, under steps.
        let across = 0.875;
        let height = 1.05;
        b.block(at(side * across, height - 0.02, end * 9.02), vec3(0.62, 0.56, 0.28), FRAME);
        b.block(at(side * 0.96, 1.33, end * 9.12), vec3(0.66, 0.11, 0.38), FRAME);
        b.cylinder(at(side * across, height, end * 9.10), at(side * across, height, end * 9.30), 0.14, 12, UNDERFRAME);
        b.cylinder(at(side * across, height, end * 9.30), at(side * across, height, end * 9.45), 0.10, 12, STEEL);
        b.slab_at(
            end_wall(end, 0.0),
            &rounded_rect(0.06, vec2(side * across, height), vec2(0.55, 0.36)),
            9.43,
            9.49,
            BLACK,
            true,
        );
        // Frame beside the coupling, reaching low.
        b.block(at(side * 1.32, 0.80, end * 8.58), vec3(0.10, 0.42, 0.86), FRAME);
        b.block(at(side * 1.24, 0.72, end * 7.80), vec3(0.16, 0.22, 0.92), UNDERFRAME);
        b.face(
            [
                at(side * 1.462, FRAME_BOTTOM, end * 7.25),
                at(side * 1.462, FRAME_BOTTOM, end * 8.15),
                at(side * 1.44, 0.80, end * 8.15),
                at(side * 1.44, 0.80, end * 7.62),
            ],
            at(side, 0.0, 0.0),
            FRAME,
        );
        b.block(at(side * 1.295, 0.70, end * 8.62), vec3(0.14, 0.18, 0.60), UNDERFRAME);
        // Snow plough: yellow blades on a grey plate, the outer ones swept back.
        let blade = |right: f32, up: f32| {
            at(side * right, up, end * (8.78 - f32::max(0.0, right - 0.45) * 0.55 + (0.5 - up) * 0.25))
        };
        let plate = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, high: f32, proud: f32, color: Color| {
            let shift = at(0.0, 0.0, end * proud);
            b.face(
                [blade(from, low) + shift, blade(to, low) + shift, blade(to, high) + shift, blade(from, high) + shift],
                at(0.0, 0.0, end),
                color,
            );
            b.face(
                [blade(from, low), blade(to, low), blade(to, high), blade(from, high)],
                at(0.0, 0.0, -end),
                UNDERFRAME,
            );
        };
        plate(b, 0.0, 0.45, 0.30, 0.56, 0.0, UNDERFRAME);
        plate(b, 0.45, 1.15, 0.30, 0.60, 0.0, UNDERFRAME);
        plate(b, 0.0, 0.13, 0.25, 0.45, 0.02, YELLOW);
        plate(b, 0.50, 0.93, 0.24, 0.50, 0.02, YELLOW);
        // Brake hoses with their taps.
        for (along, tap) in [(0.42, RED), (0.58, YELLOW)] {
            b.bar(at(side * along, 1.08, 8.90 * end), at(side * along, 1.02, 9.08 * end), 0.08, tap);
            b.bar(at(side * along, 1.02, 9.06 * end), at(side * (along + 0.02), 0.62, 9.12 * end), 0.045, BLACK);
            b.bar(at(side * (along + 0.02), 0.64, 9.12 * end), at(side * (along + 0.03), 0.56, 9.10 * end), 0.06, tap);
        }
    }
    // Headlight over the windscreen, behind glass.
    patch_end(
        b,
        end,
        [vec2(-0.25, GLASS_TOP - 0.01), vec2(0.25, GLASS_TOP - 0.01), vec2(0.285, 3.68), vec2(-0.285, 3.68)],
        BLACK,
        0.007,
        4,
    );
    patch_end(
        b,
        end,
        [vec2(-0.225, 3.45), vec2(0.225, 3.45), vec2(0.25, 3.655), vec2(-0.25, 3.655)],
        GLASS.darkened(0.25),
        0.011,
        4,
    );
    let lamp = on_end(end, 0.0, 3.545, 0.0);
    let leaning = at(0.0, 0.72, 0.70 * end);
    b.tipped_cylinder(
        lamp - leaning * 0.03,
        lamp + leaning * 0.02,
        0.075,
        16,
        BLACK,
        if end > 0.0 { LIT } else { UNLIT },
        end > 0.0,
    );
    // Coupling.
    b.block(at(0.0, 1.03, 8.98 * end), vec3(1.1, 0.34, 0.10), UNDERFRAME);
    b.block(at(0.0, 1.02, 9.13 * end), vec3(0.07, 0.16, 0.30), UNDERFRAME.lightened(0.08));
    b.bar(at(0.0, 0.97, 9.20 * end), at(0.0, 0.50, 9.12 * end), 0.06, UNDERFRAME.lightened(0.08));
    b.block(at(0.0, 0.72, 8.75 * end), vec3(2.1, 0.5, 0.2), UNDERFRAME);
}

fn add_roof(b: &mut ModelBuilder) {
    let eave_width = 1.47;
    let deck_width = 1.15;
    let high = 3.78;
    let high_end = 1.92;
    b.face(
        [
            at(-deck_width, DECK_TOP, -ROOM_END),
            at(deck_width, DECK_TOP, -ROOM_END),
            at(deck_width, DECK_TOP, ROOM_END),
            at(-deck_width, DECK_TOP, ROOM_END),
        ],
        Vec3::Y,
        ROOF,
    );
    // The middle hatch is higher.
    b.block(at(0.0, (DECK_TOP + high) / 2.0, 0.0), vec3(2.0 * 1.09, high - DECK_TOP, 2.0 * high_end), ROOF);
    for side in [-1.0, 1.0] {
        let lift = at(side * (DECK_TOP - WALL_TOP), eave_width - deck_width, 0.0).normalize();
        let patch = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, top: f32, color: Color, proud: f32| {
            let point = |up: f32, along: f32| {
                at(side * lerp(eave_width, deck_width, up), lerp(WALL_TOP, DECK_TOP, up), along) + lift * proud
            };
            b.face([point(low, from), point(low, to), point(top, to), point(top, from)], lift, color);
        };
        patch(b, -ROOM_END, ROOM_END, 0.0, 1.0, ROOF, 0.0);
        patch(b, -high_end, high_end, 0.02, 1.17, ROOF, 0.03);
        // Hinges in a dark gutter, joints between the hatches.
        patch(b, -ROOM_END, ROOM_END, -0.02, 0.20, BLACK, 0.035);
        for i in -12..=12 {
            patch(b, i as f32 * 0.49 - 0.02, i as f32 * 0.49 + 0.02, 0.04, 0.17, BRIGHT, 0.045);
        }
        for end in [-1.0, 1.0] {
            patch(b, end * high_end - 0.012, end * high_end + 0.012, 0.02, 1.10, BLACK, 0.04);
            // Louvres beside the cab.
            for spot in [3.95, 5.28] {
                patch(b, end * spot - 0.65, end * spot + 0.65, 0.22, 0.97, ROOF.darkened(0.25), 0.012);
                patch(b, end * spot - 0.60, end * spot + 0.60, 0.38, 0.90, BLACK, 0.018);
                for slat in 1..8 {
                    patch(
                        b,
                        end * spot - 0.60,
                        end * spot + 0.60,
                        0.38 + slat as f32 * 0.065 - 0.012,
                        0.38 + slat as f32 * 0.065 + 0.012,
                        ROOF,
                        0.024,
                    );
                }
            }
        }
    }
    for end in [-1.0, 1.0] {
        add_pantograph(b, end * INNER_HINGE, -end, false);
        // The outer one at the rear is a mesh of its own, as it can be raised.
        if end > 0.0 {
            add_pantograph(b, OUTER_HINGE, 1.0, false);
        }
        // Aerials on the cab.
        b.cylinder(
            at(0.0, ROOF_TOP, end * 7.55),
            at(0.0, ROOF_TOP + 0.09, end * 7.55),
            0.11,
            14,
            if end > 0.0 { ROOF } else { BRIGHT },
        );
        b.cylinder(at(0.35, ROOF_TOP, end * 6.40), at(0.35, ROOF_TOP + 0.16, end * 6.40), 0.035, 8, BRIGHT);
    }
    // The copper bar that joins them, on insulators.
    b.bar(at(0.45, 4.02, -3.2), at(0.45, 4.02, 3.2), 0.05, COPPER);
    for spot in [-3.0, -1.95, -0.75, 0.65, 1.55, 3.0] {
        let foot = if f32::abs(spot) < high_end { high } else { DECK_TOP };
        b.cylinder(at(0.45, foot, spot), at(0.45, 4.0, spot), 0.05, 8, INSULATOR);
        for rib in steps(foot + 0.05, 0.055, 3.97) {
            b.cylinder(at(0.45, rib, spot), at(0.45, rib + 0.02, spot), 0.08, 8, INSULATOR);
        }
    }
    // Main switches and the surge arrester.
    for (across, spot, radius, color) in
        [(-0.4, -1.45, 0.10, RED), (-0.4, -1.1, 0.09, INSULATOR), (-0.4, -0.7, 0.10, INSULATOR)]
    {
        b.cylinder(at(across, high, spot), at(across, 4.08, spot), radius, 10, color);
        b.block(at(across, 4.10, spot), vec3(0.16, 0.06, 0.16), BRIGHT);
    }
    b.bar(at(-0.4, 4.10, -1.45), at(-0.4, 4.10, -0.7), 0.04, COPPER);
}

const OUTER_HINGE: f32 = 5.15;
const INNER_HINGE: f32 = 3.70;
/// A pantograph whose knee points forward (1) or back (-1).
fn add_pantograph(b: &mut ModelBuilder, hinge: f32, way: f32, raised: bool) {
    // Folded it stays within the locomotive's 4.248 m, raised it touches the wire.
    let head_height = if raised { WIRE_HEIGHT - RAIL_TOP - 0.03 } else { 4.21 };
    let base_height = 3.94;
    let lower_arm = 1.68;
    let upper_arm = 1.95;
    let foot = at(0.0, base_height, hinge);
    let mut knee = at(0.0, 4.09, hinge + way * 1.66);
    let mut head = at(0.0, head_height, hinge - way * 0.22);
    if raised {
        let rise = head_height - base_height;
        let along = (lower_arm * lower_arm - upper_arm * upper_arm + rise * rise) / (2.0 * rise);
        let sideways = f32::sqrt(f32::max(0.0, lower_arm * lower_arm - along * along));
        knee = at(0.0, base_height + along, hinge + way * sideways);
        head = at(0.0, head_height, hinge);
    }
    let middle = hinge + way * 0.20;
    for side in [-1.0, 1.0] {
        for spot in [-0.42, 0.42] {
            b.cylinder(
                at(side * 0.52, DECK_TOP, middle + spot),
                at(side * 0.52, 3.88, middle + spot),
                0.06,
                8,
                INSULATOR,
            );
        }
        b.bar(at(side * 0.52, 3.92, middle - 0.52), at(side * 0.52, 3.92, middle + 0.52), 0.09, RED);
        b.bar(knee + vec3(side * 0.06, 0.0, 0.0), head + vec3(side * 0.34, -0.05, 0.0), 0.035, BRIGHT);
    }
    for spot in [-0.42, -0.2, 0.42] {
        b.bar(at(-0.52, 3.92, middle + spot), at(0.52, 3.92, middle + spot), 0.07, RED);
    }
    b.bar(foot, knee, 0.10, RED);
    // The rod that keeps the upper arm at its angle.
    b.bar(foot + at(0.0, -0.04, way * 0.35), knee + at(0.0, -0.10, way * 0.10), 0.03, BRIGHT);
    for spot in [-0.15, 0.15] {
        let strip = head + at(0.0, 0.0, spot);
        b.bar(strip + vec3(-0.52, 0.0, 0.0), strip + vec3(0.52, 0.0, 0.0), 0.045, BLACK);
        for side in [-1.0, 1.0] {
            b.bar(strip + vec3(side * 0.52, 0.0, 0.0), strip + vec3(side * 0.74, -0.07, 0.0), 0.03, STEEL);
            b.bar(strip + vec3(side * 0.74, -0.07, 0.0), strip + vec3(side * 0.87, -0.24, 0.0), 0.03, STEEL);
        }
    }
}

fn add_underframe(b: &mut ModelBuilder) {
    // Closes the body from below.
    b.block(at(0.0, FRAME_BOTTOM + 0.02, 0.0), vec3(2.88, 0.06, 2.0 * CAB_SEAM), UNDERFRAME);
    b.block(at(0.0, FRAME_BOTTOM + 0.02, 0.0), vec3(2.4, 0.06, 17.8), UNDERFRAME);
    // Transformer, with cabinets, pumps and tanks beside it.
    b.block(at(0.0, 0.64, 0.05), vec3(2.2, 0.66, 1.8), UNDERFRAME);
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            b.block(at(side * 1.12, 0.74, end * 1.50), vec3(0.50, 0.46, 0.70), FRAME);
            b.block(at(side * 1.375, 0.74, end * 1.50), vec3(0.02, 0.38, 0.60), FRAME.lightened(0.06));
            for along in [-0.17, 0.17] {
                b.block(at(side * 1.39, 0.72, end * 1.50 + along), vec3(0.01, 0.08, 0.08), YELLOW);
            }
            b.block(at(side * 1.14, 0.76, end * 1.02), vec3(0.44, 0.38, 0.16), UNDERFRAME.lightened(0.05));
            b.block(at(side * 1.10, 0.80, end * 2.15), vec3(0.44, 0.30, 0.30), FRAME);
        }
        b.cylinder(at(side * 1.28, 0.72, 0.05), at(side * 1.28, 0.72, 0.55), 0.17, 14, FRAME);
        b.bar(at(side * 1.28, 0.72, 0.55), at(side * 1.28, 0.76, 0.74), 0.08, BRIGHT);
        b.block(at(side * 1.24, 0.82, -0.45), vec3(0.24, 0.26, 0.30), FRAME);
        b.block(at(side * 1.365, 0.62, -0.45), vec3(0.02, 0.14, 0.18), WHITE);
    }
}

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        // The frame dips between the wheels.
        for end in [-1.0, 1.0] {
            b.block(at(side * 1.06, 0.88, end * 1.45), vec3(0.18, 0.14, 1.5), UNDERFRAME);
            b.face(
                [
                    at(side * 1.16, 0.94, end * 0.72),
                    at(side * 1.16, 0.36, end * 0.42),
                    at(side * 1.16, 0.36, 0.0),
                    at(side * 1.16, 0.94, 0.0),
                ],
                at(side, 0.0, 0.0),
                FRAME,
            );
            b.face(
                [
                    at(side * 0.98, 0.94, end * 0.72),
                    at(side * 0.98, 0.36, end * 0.42),
                    at(side * 1.16, 0.36, end * 0.42),
                    at(side * 1.16, 0.94, end * 0.72),
                ],
                at(0.0, 0.0, end),
                UNDERFRAME,
            );
        }
        b.block(at(side * 1.07, 0.36, 0.0), vec3(0.18, 0.03, 0.84), UNDERFRAME);
        // Springs carrying the body, and the dampers.
        for along in [-0.22, 0.22] {
            for coil in 0..3 {
                b.cylinder(
                    at(side * 1.06, 0.80 + coil as f32 * 0.065, along),
                    at(side * 1.06, 0.84 + coil as f32 * 0.065, along),
                    0.17,
                    12,
                    STEEL,
                );
            }
        }
        b.cylinder(at(side * 1.26, 0.40, -0.50), at(side * 1.26, 0.78, -0.50), 0.05, 10, UNDERFRAME.lightened(0.08));
        b.cylinder(at(side * 1.26, 0.78, -0.50), at(side * 1.26, 0.95, -0.50), 0.03, 8, STEEL);
        b.cylinder(at(side * 1.27, 0.66, -0.20), at(side * 1.27, 0.74, 0.42), 0.055, 10, UNDERFRAME.lightened(0.08));
        b.cylinder(at(side * 1.27, 0.74, 0.42), at(side * 1.27, 0.77, 0.68), 0.03, 8, BRIGHT);
        b.block(at(side * 1.20, 0.84, 0.75), vec3(0.24, 0.26, 0.12), FRAME);
        for axle in [-1.0, 1.0] {
            let along = axle * AXLE_SPACING / 2.0;
            b.cylinder(
                at(side * (WHEEL_CENTRE - 0.07), WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                WHEEL_RADIUS,
                28,
                STEEL,
            );
            // Brake discs on the wheels.
            b.cylinder(
                at(side * WHEEL_CENTRE, WHEEL_RADIUS, along),
                at(side * (WHEEL_CENTRE + 0.085), WHEEL_RADIUS, along),
                WHEEL_RADIUS - 0.10,
                28,
                UNDERFRAME.lightened(0.06),
            );
            b.cylinder(
                at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, along),
                at(side * 1.05, WHEEL_RADIUS, along),
                0.14,
                12,
                STEEL,
            );
            // Axle box between two springs.
            b.block(at(side * 1.08, 0.60, along), vec3(0.22, 0.22, 0.86), UNDERFRAME);
            b.tipped_cylinder(
                at(side * 1.05, WHEEL_RADIUS, along),
                at(side * 1.25, WHEEL_RADIUS, along),
                0.16,
                14,
                FRAME,
                FRAME.lightened(0.06),
                false,
            );
            for spring in [-0.33, 0.33] {
                for coil in 0..3 {
                    b.cylinder(
                        at(side * 1.10, 0.71 + coil as f32 * 0.05, along + spring),
                        at(side * 1.10, 0.74 + coil as f32 * 0.05, along + spring),
                        0.12,
                        10,
                        STEEL,
                    );
                }
            }
        }
    }
    for axle in [-1.0, 1.0] {
        let along = axle * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.10, 12, STEEL);
        b.block(at(0.0, 0.64, along - axle * 0.55), vec3(1.2, 0.58, 0.75), UNDERFRAME);
    }
    b.block(at(0.0, 0.76, 0.0), vec3(2.0, 0.26, 0.7), UNDERFRAME);
}
