//! Bombardier Traxx MS3, class 388 of ČD Cargo and RegioJet. Heights are above the rail top. It is measured on the
//! drawing in the data sheet of the leasing company Akiem, with the 18.9 m over buffers as the scale: pivots 10.44 m and
//! bogie axles 2.6 m apart, wheels of 1.25 m. What the drawing does not show is from photographs.

use super::cab_shell::edge_at;
use super::electric_parts::{
    BLACK, BRIGHT, DECK_TOP, STEEL, UNDERFRAME, YELLOW, add_buffer, add_coupling, add_hoses, add_pantograph,
    add_plough, build_bogie,
};
use super::{Pantograph, VehicleModel, steps};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, moved, rounded, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Vec3, vec2, vec3};
use sim::math::lerp;
use std::sync::LazyLock;

mod livery;
mod shell;

pub use livery::Livery;

use livery::Paint;
use shell::{GROOVE, SHELL};

/// Half the length over buffers.
const HALF_LENGTH: f32 = 9.45;
/// Half the width between the walls.
const WALL: f32 = 1.47;
const AXLE_SPACING: f32 = 2.6;
const FRAME_BOTTOM: f32 = 0.99;
const FRAME_TOP: f32 = 1.42;
/// The front leans back between these two, up to the windscreen.
pub(super) const LIP_BOTTOM: f32 = 2.36;
pub(super) const GLASS_BOTTOM: f32 = 2.46;
pub(super) const WALL_TOP: f32 = 3.35;
const ROOF_TOP: f32 = 3.86;
/// Between the cabs, where the roof is grey and lower.
const ROOM_END: f32 = 6.06;
/// From here on the cab gets narrower.
const CAB_SEAM: f32 = 7.80;
/// Half the width of the front between its rounded corners.
const FRONT_SIDE: f32 = 1.10;
/// The pantographs stand in pairs, with their knees away from each other.
const OUTER_HINGE: f32 = 5.40;
const INNER_HINGE: f32 = 4.30;

const WHITE: Color = Color::srgb_u8(0xe4, 0xe6, 0xe9);
const RAIL: Color = Color::srgb(0.70, 0.71, 0.73);
const GLASS: Color = Color::srgb(0.20, 0.28, 0.32);
const LIT: Color = Color::srgb(1.0, 0.97, 0.85);
const TAIL_LIT: Color = Color::srgb(0.95, 0.10, 0.08);
const UNLIT: Color = Color::srgb(0.55, 0.57, 0.58);
const TAIL_UNLIT: Color = Color::srgb(0.38, 0.16, 0.15);

/// Half width and half length of the body at a height.
pub(super) fn cab_at(height: f32) -> (f32, f32) {
    let level = SHELL.level_at(height);
    (level.width, level.length)
}

/// Half the width of the hood over the windscreen.
fn hood_side(height: f32) -> f32 {
    lerp(1.04, 0.66, (height - WALL_TOP) / (ROOF_TOP - WALL_TOP))
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, AXLE_SPACING)));
    let paint = livery.paint();
    let body = ModelBuilder::make(|b| {
        build_body(b, &paint);
        (paint.lettering)(b);
    });
    let rear = |is_raised| ModelBuilder::make(|b| add_pantograph(b, -OUTER_HINGE, -1.0, is_raised, paint.pantograph));
    VehicleModel {
        body,
        bogie: &BOGIE,
        pantograph: Some(Pantograph { lowered: rear(false), raised: rear(true) }),
        load: None,
    }
}

fn build_body(b: &mut ModelBuilder, paint: &Paint) {
    let middle = SHELL.middle();
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            let ends = (side, end);
            SHELL.fill(b, ends, (FRAME_BOTTOM, FRAME_TOP), |_| (0.0, middle), paint.frame, 0.0, 1.0);
            SHELL.fill(b, ends, (FRAME_TOP, WALL_TOP), |_| (0.0, middle), paint.wall, 0.0, 1.0);
            SHELL.fill(b, ends, (WALL_TOP, ROOF_TOP), |_| (ROOM_END, middle), paint.cab_roof, 0.0, 1.0);
            SHELL.close_cab(b, ends, ROOM_END, WALL_TOP, paint.cab_top);
        }
        (paint.bands)(b, side);
        for end in [-1.0, 1.0] {
            add_side(b, side, end, paint);
        }
    }
    for end in [-1.0, 1.0] {
        add_end(b, end, paint);
    }
    add_roof(b, paint);
    add_underframe(b, paint);
}

fn add_side(b: &mut ModelBuilder, side: f32, end: f32, paint: &Paint) {
    let ends = (side, end);
    let wall = side_wall(side, WALL);
    // To the right of someone looking at the side.
    let way = side * end;
    let place = |along: f32, height: f32, out: f32| wall.transform_point3(vec3(way * along, height, out));
    let patch = |b: &mut ModelBuilder,
                 (from, to): (f32, f32),
                 (bottom, top): (f32, f32),
                 radius: f32,
                 proud: f32,
                 color: Color| {
        let centre = vec2(way * (from + to) / 2.0, (bottom + top) / 2.0);
        b.slab_at(wall, &rounded_rect(radius, centre, vec2(to - from, top - bottom)), 0.0, proud, color, false);
    };
    let joint = Color::srgb(0.20, 0.21, 0.24);
    // The wall of the machine room, and the seam near its bottom.
    let edge = |_| (ROOM_END - 0.01, ROOM_END + 0.01);
    SHELL.fill(b, ends, (FRAME_TOP, WALL_TOP), edge, joint, 0.011, 1.0);
    SHELL.fill(b, ends, (1.588, 1.60), |_| (0.0, ROOM_END - 0.01), joint, 0.011, 1.0);

    // The door has no window.
    const DOOR: (f32, f32) = (6.42, 7.08);
    const DOOR_BOTTOM: f32 = 1.62;
    const DOOR_TOP: f32 = 3.27;
    for along in [DOOR.0, DOOR.1] {
        patch(b, (along - 0.008, along + 0.008), (DOOR_BOTTOM, DOOR_TOP), 0.004, 0.013, joint);
    }
    for height in [DOOR_BOTTOM, DOOR_TOP] {
        patch(b, DOOR, (height - 0.008, height + 0.008), 0.004, 0.013, joint);
    }
    for height in [2.40, 1.87] {
        patch(b, (7.00, 7.05), (height - 0.10, height + 0.10), 0.02, 0.035, RAIL);
        patch(b, (6.84, 7.05), (height - 0.012, height + 0.012), 0.01, 0.05, RAIL);
    }
    b.bar(place(6.96, 1.71, 0.05), place(6.50, 1.71, 0.05), 0.026, RAIL);
    b.bar(place(6.50, 1.70, 0.05), place(6.47, 1.82, 0.05), 0.026, RAIL);
    for along in [6.30, 7.195] {
        patch(b, (along - 0.055, along + 0.055), (1.32, 3.31), 0.01, 0.014, joint.lightened(0.25));
        b.bar(place(along, 1.27, 0.045), place(along, 3.30, 0.045), 0.036, RAIL);
    }
    // The camera that replaces a mirror.
    b.tipped_cylinder(place(6.17, 2.95, -0.02), place(6.17, 2.95, 0.07), 0.07, 14, WHITE, WHITE, false);
    // The side window, cut off along the groove.
    let window = |grown: f32| {
        [(7.33, 2.67), (7.86, 2.67), (7.86, 3.03), (7.71, 3.26), (7.33, 3.26)].map(|(along, height)| {
            let from_middle = vec2(along, height) - vec2(7.60, 2.96);
            let grown = from_middle + from_middle.signum() * grown;
            (vec2(7.60, 2.96) + grown) * vec2(way, 1.0)
        })
    };
    b.slab_at(wall, &rounded(0.08, &window(0.045)), 0.0, 0.016, BLACK, false);
    b.slab_at(wall, &rounded(0.06, &window(0.0)), 0.0, 0.021, GLASS, false);
    // The rail beside the groove.
    let rail =
        |(along, height): (f32, f32), out: f32| SHELL.point(side, end, height, SHELL.place_along(height, along), out);
    const RAIL_AT: [(f32, f32); 4] = [(8.70, 1.50), (8.70, 1.76), (8.62, 2.04), (8.42, 2.42)];
    for ends in RAIL_AT.windows(2) {
        b.bar(rail(ends[0], 0.05), rail(ends[1], 0.05), 0.03, RAIL);
    }
    for at in [RAIL_AT[0], RAIL_AT[3]] {
        b.bar(rail(at, 0.05), rail(at, -0.02), 0.028, RAIL);
    }
    // The groove itself.
    let groove = |h: f32, by: f32| SHELL.place_along(h, edge_at(&GROOVE, h) + by);
    SHELL.fill(b, ends, (FRAME_TOP, 3.33), |h| (groove(h, -0.045), groove(h, -0.035)), joint, 0.011, 0.02);

    // A step in the frame, a ladder below it, and sockets.
    patch(b, (6.49, 7.00), (1.10, 1.31), 0.03, 0.008, BLACK);
    patch(b, (6.52, 6.97), (1.12, 1.15), 0.005, 0.02, BRIGHT);
    for step in [0.52, 0.79] {
        b.block_at(moved(wall, way * 6.745, step, -0.09), vec3(0.36, 0.035, 0.20), STEEL);
    }
    for along in [6.55, 6.94] {
        b.bar(place(along, 0.48, -0.02), place(along, 1.06, -0.02), 0.035, UNDERFRAME);
    }
    let socket = |h: f32| (SHELL.place_along(h, 7.98), SHELL.place_along(h, 8.26));
    SHELL.fill(b, ends, (1.14, 1.34), socket, BLACK, 0.006, 1.0);
    patch(b, (2.44, 2.68), (1.17, 1.36), 0.04, 0.008, BLACK);
    // The frame reaches lower at the cab.
    b.face(
        [
            at(side * 1.46, FRAME_BOTTOM + 0.01, end * 7.62),
            at(side * 1.46, FRAME_BOTTOM + 0.01, end * 8.30),
            at(side * 1.45, 0.83, end * 8.30),
            at(side * 1.45, 0.83, end * 7.90),
        ],
        at(side, 0.0, 0.0),
        paint.frame,
    );
    b.face(
        [
            at(side * 1.46, FRAME_BOTTOM + 0.01, end * 8.30),
            at(side * 1.36, FRAME_BOTTOM + 0.01, end * 8.74),
            at(side * 1.35, 0.83, end * 8.74),
            at(side * 1.45, 0.83, end * 8.30),
        ],
        at(side, 0.0, end * 0.2),
        paint.frame,
    );
}

fn add_end(b: &mut ModelBuilder, end: f32, paint: &Paint) {
    let middle = SHELL.middle();
    for side in [-1.0, 1.0] {
        let ends = (side, end);
        // From the middle to so far across at the bottom and at the top.
        let front =
            |b: &mut ModelBuilder, (bottom, top): (f32, f32), (low, high): (f32, f32), color: Color, proud: f32| {
                let across = |h: f32| lerp(low, high, (h - bottom) / (top - bottom));
                SHELL.fill(b, ends, (bottom, top), |h| (SHELL.place_across(h, across(h)), middle), color, proud, 0.05);
            };
        front(b, (FRAME_TOP, GLASS_BOTTOM), (FRONT_SIDE, FRONT_SIDE), paint.front, 0.005);
        let (edge, height) = paint.front_edge;
        front(b, (FRAME_TOP, FRAME_TOP + height), (FRONT_SIDE, FRONT_SIDE), edge, 0.010);
        // A dark lip under the windscreen, the hood over it, and one pane between them.
        front(b, (2.12, GLASS_BOTTOM), (0.72, 1.08), paint.hood, 0.010);
        front(b, (GLASS_BOTTOM, WALL_TOP), (1.10, hood_side(WALL_TOP)), BLACK, 0.018);
        front(b, (2.54, 3.29), (1.02, 0.97), GLASS, 0.024);
        front(b, (WALL_TOP, ROOF_TOP), (hood_side(WALL_TOP), hood_side(ROOF_TOP)), paint.hood, 0.018);
        // Wipers, from the middle to both sides.
        b.bar(SHELL.on_end(end, side * 0.10, 2.50, 0.05), SHELL.on_end(end, side * 0.05, 3.12, 0.05), 0.022, BLACK);
        b.bar(SHELL.on_end(end, side * 0.12, 2.50, 0.06), SHELL.on_end(end, side * 0.46, 2.72, 0.05), 0.022, BLACK);
        // The rail under the windscreen.
        let rail = SHELL.on_end(end, side * 1.0, 2.40, 0.07);
        b.bar(rail.with_x(0.0), rail, 0.032, RAIL);
        b.bar(rail, SHELL.on_end(end, side * 1.0, 2.36, 0.0), 0.028, RAIL);
        // Lamps on the corner, behind one glass: headlight above, tail light below.
        let lamp = |inner: f32| {
            move |h: f32| {
                let outer = SHELL.place_along(h, SHELL.level_at(h).length - 0.12);
                (outer, SHELL.place_across(h, inner + (h - 1.75).max(0.0) * 0.4))
            }
        };
        SHELL.fill(b, ends, (1.55, 2.05), lamp(0.95), GLASS.darkened(0.45), 0.014, 0.05);
        for (height, radius, is_tail) in [(1.86, 0.075, false), (1.67, 0.075, true)] {
            let is_lit = is_tail == (end < 0.0);
            let colour =
                if is_tail { if is_lit { TAIL_LIT } else { TAIL_UNLIT } } else { if is_lit { LIT } else { UNLIT } };
            let centre = SHELL.on_end(end, side * 1.09, height, 0.0);
            let outward = at(side * 0.30, 0.0, end).normalize();
            b.tipped_cylinder(centre - outward * 0.05, centre + outward * 0.03, radius, 16, BLACK, colour, is_lit);
        }
        // Handles.
        for (across, low, high) in [(0.86, 1.62, 1.82), (0.36, 2.20, 2.30)] {
            let handle = |height: f32| SHELL.on_end(end, side * across, height, 0.04);
            b.bar(handle(low), handle(high), 0.035, WHITE);
        }
        add_buffer(b, end, side, HALF_LENGTH, UNDERFRAME);
        b.block(at(side * 1.26, 0.72, end * 7.80), vec3(0.14, 0.22, 0.80), UNDERFRAME);
        add_plough(b, end, side, HALF_LENGTH, paint.plough);
        add_hoses(b, end, side, HALF_LENGTH);
    }
    // The step along the bottom of the front.
    b.block(at(0.0, 1.435, end * 9.14), vec3(2.3, 0.05, 0.26), BLACK);
    // Headlight in the hood.
    let lamp = SHELL.on_end(end, 0.0, 3.58, 0.0);
    let leaning = at(0.0, 0.55, 0.83 * end);
    let light = if end > 0.0 { LIT } else { UNLIT };
    b.tipped_cylinder(lamp - leaning * 0.03, lamp + leaning * 0.025, 0.075, 16, BLACK, light, end > 0.0);
    add_coupling(b, end, HALF_LENGTH);
}

fn add_roof(b: &mut ModelBuilder, paint: &Paint) {
    const EAVE_WIDTH: f32 = 1.47;
    const DECK_WIDTH: f32 = 1.13;
    let corner = |side: f32, end: f32| at(side * DECK_WIDTH, DECK_TOP, end * ROOM_END);
    b.face([corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], Vec3::Y, paint.roof);
    for side in [-1.0, 1.0] {
        let lift = at(side * (DECK_TOP - WALL_TOP), EAVE_WIDTH - DECK_WIDTH, 0.0).normalize();
        let patch = |b: &mut ModelBuilder, from: f32, to: f32, low: f32, top: f32, color: Color, proud: f32| {
            let point = |up: f32, along: f32| {
                at(side * lerp(EAVE_WIDTH, DECK_WIDTH, up), lerp(WALL_TOP, DECK_TOP, up), along) + lift * proud
            };
            b.face([point(low, from), point(low, to), point(top, to), point(top, from)], lift, color);
        };
        patch(b, -ROOM_END, ROOM_END, 0.0, 1.0, paint.roof, 0.0);
        // A dark gutter with hinges, joints between the hatches, and louvres beside the cabs.
        patch(b, -ROOM_END, ROOM_END, -0.02, 0.10, BLACK, 0.012);
        for i in -8..=8 {
            patch(b, i as f32 * 0.72 - 0.03, i as f32 * 0.72 + 0.03, 0.0, 0.09, paint.roof.lightened(0.2), 0.02);
        }
        for end in [-1.0, 1.0] {
            for spot in [1.96, 2.20, 4.03] {
                patch(b, end * spot - 0.012, end * spot + 0.012, 0.10, 1.0, BLACK, 0.012);
            }
            let (from, to) = (end * 4.99 - 0.88, end * 4.99 + 0.88);
            patch(b, from, to, 0.20, 0.94, paint.roof.darkened(0.45), 0.012);
            for slat in steps(from + 0.03, 0.08, to - 0.03) {
                patch(b, slat, slat + 0.035, 0.22, 0.92, paint.roof, 0.018);
            }
        }
    }
    for end in [-1.0, 1.0] {
        add_pantograph(b, end * INNER_HINGE, -end, false, paint.pantograph);
        // The outer one at the rear is a mesh of its own, as it can be raised.
        if end > 0.0 {
            add_pantograph(b, OUTER_HINGE, 1.0, false, paint.pantograph);
        }
        // What carries the arms over the cab, aerials and horns.
        b.block(at(0.0, 3.93, end * 7.04), vec3(0.10, 0.14, 0.10), UNDERFRAME);
        b.cylinder(at(0.45, ROOF_TOP - 0.02, end * 6.60), at(0.45, 3.98, end * 6.60), 0.06, 10, WHITE);
        for side in [-1.0, 1.0] {
            b.tipped_cylinder(
                at(side * 0.55, 3.92, end * 7.30),
                at(side * 0.55, 3.92, end * 7.58),
                0.06,
                12,
                UNDERFRAME,
                BLACK,
                false,
            );
            b.block(at(side * 0.55, 3.86, end * 7.36), vec3(0.05, 0.10, 0.05), UNDERFRAME);
        }
    }
    // The line that joins them, on insulators.
    b.bar(at(0.45, 4.02, -2.3), at(0.45, 4.02, 2.3), 0.05, STEEL);
    let insulator = |b: &mut ModelBuilder, across: f32, spot: f32, radius: f32, color: Color| {
        b.cylinder(at(across, DECK_TOP, spot), at(across, 4.0, spot), radius * 0.6, 8, color);
        for rib in steps(DECK_TOP + 0.05, 0.055, 3.97) {
            b.cylinder(at(across, rib, spot), at(across, rib + 0.02, spot), radius, 10, color);
        }
    };
    for spot in [-2.2, -1.1, 0.0, 1.1, 2.2] {
        insulator(b, 0.45, spot, 0.08, BRIGHT);
    }
    for (spot, color) in [(-1.4, paint.insulator), (-0.9, paint.insulator), (-0.3, BRIGHT), (0.8, BRIGHT)] {
        insulator(b, -0.40, spot, 0.12, color);
        b.block(at(-0.40, 4.02, spot), vec3(0.16, 0.05, 0.16), STEEL);
    }
    b.bar(at(-0.40, 4.03, -1.4), at(-0.40, 4.03, 0.8), 0.04, STEEL);
}

fn add_underframe(b: &mut ModelBuilder, paint: &Paint) {
    // Closes the body from below.
    b.block(at(0.0, FRAME_BOTTOM + 0.02, 0.0), vec3(2.88, 0.06, 2.0 * CAB_SEAM), UNDERFRAME);
    b.block(at(0.0, FRAME_BOTTOM + 0.02, 0.0), vec3(2.4, 0.06, 17.7), UNDERFRAME);
    // Transformer between cabinets.
    b.block(at(0.0, 0.62, 0.0), vec3(2.3, 0.72, 2.0), UNDERFRAME);
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            let cabinet = end * 1.985;
            b.block(at(side * 1.05, 0.68, cabinet), vec3(0.62, 0.56, 0.79), UNDERFRAME.lightened(0.04));
            b.block(at(side * 1.365, 0.76, cabinet), vec3(0.02, 0.32, 0.70), paint.frame.darkened(0.3));
            for along in [-0.24, 0.24] {
                b.block(at(side * 1.38, 0.78, cabinet + along), vec3(0.01, 0.07, 0.07), YELLOW);
            }
        }
        b.block(at(side * 1.18, 0.60, 0.35), vec3(0.10, 0.40, 0.80), UNDERFRAME.lightened(0.05));
        b.cylinder(at(side * 1.22, 0.66, -0.75), at(side * 1.22, 0.66, -0.25), 0.14, 14, UNDERFRAME.lightened(0.08));
    }
}
