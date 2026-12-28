//! Open coach Bpee237 of České dráhy, built by RÁBA Győr. Heights are above the rail top. Published
//! sizes: 24.5 m over buffers and bogie pivots 17.2 m apart (atlasvozu.cz); the bogie itself is marked
//! 2.50 m between axles. The rest is measured on photographs of 61 54 20-70 005, 019 and 030, with
//! the ten evenly spaced windows and the pivots as the scale.

use super::VehicleModel;
use crate::lettering::{Picture, Style};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Vec3, vec2, vec3};
use sim::math::round_to_int;
use std::f32::consts::FRAC_PI_2;
use std::iter;
use std::sync::LazyLock;

const LENGTH: f32 = 24.5;
const AXLE_SPACING: f32 = 2.5;
const WHEEL_RADIUS: f32 = 0.46;
const WHEEL_CENTRE: f32 = 0.75;
const HALF_LENGTH: f32 = 12.0;
const HALF_WIDTH: f32 = 1.41;
const WALL_BOTTOM: f32 = 0.98;
const WHITE_TOP: f32 = 1.79;
const STRIPE_TOP: f32 = 1.93;
const BLUE_TOP: f32 = 3.14;
const EAVE: f32 = 3.28;
const ROOF_TOP: f32 = 4.05;
const EAVE_WIDTH: f32 = 1.385;
/// How far the roof slopes down to the ends, and how round the corners are.
const DOME_LENGTH: f32 = 0.75;
const CORNER_RADIUS: f32 = 0.15;
const WINDOW_PITCH: f32 = 1.906;
const DOOR_FROM: f32 = 10.80;
const DOOR_TO: f32 = 11.74;
const DOOR_BOTTOM: f32 = 0.69;
const DARK: Color = Color::srgb_u8(0x23, 0x2a, 0x58);
const LIGHT: Color = Color::srgb_u8(0x00, 0x85, 0xfc);
const WHITE: Color = Color::srgb(0.84, 0.86, 0.88);
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const RUBBER: Color = Color::srgb(0.13, 0.13, 0.14);
const UNDERFRAME: Color = Color::srgb(0.19, 0.19, 0.20);
const STEEL: Color = Color::srgb(0.40, 0.40, 0.41);
const ALUMINIUM: Color = Color::srgb(0.78, 0.80, 0.82);
const GLASS: Color = Color::srgb(0.15, 0.19, 0.21);
const YELLOW: Color = Color::srgb(0.95, 0.75, 0.12);
const RED: Color = Color::srgb(0.85, 0.12, 0.10);
const GREEN: Color = Color::srgb(0.05, 0.55, 0.35);
fn color_at(height: f32) -> Color {
    let stripes = [(WHITE_TOP, WHITE), (STRIPE_TOP, DARK), (BLUE_TOP, LIGHT), (EAVE, WHITE)];
    stripes.into_iter().find(|(top, _)| height < *top).map_or(DARK, |(_, color)| color)
}

fn build_body(b: &mut ModelBuilder) {
    add_shell(b);
    for side in [-1.0, 1.0] {
        add_side(b, side);
    }
    for end in [-1.0, 1.0] {
        add_end(b, end);
    }
    add_roof(b);
    add_underframe(b);
}

pub fn build() -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_bogie));
    let body = ModelBuilder::make(|b| {
        build_body(b);
        add_text(b);
    });
    VehicleModel { body, bogie: &BOGIE, pantograph: None, load: None }
}

/// A place on the roof: up from the eave by an angle, at a distance along the coach.
fn on_roof(angle: f32, along: f32, proud: f32) -> Vec3 {
    at(f32::cos(angle) * (EAVE_WIDTH + proud), EAVE + f32::sin(angle) * (ROOF_TOP - EAVE + proud), along)
}

/// The outline of the body at a height, by half its width and length.
#[derive(Clone, Copy)]
struct Level {
    height: f32,
    width: f32,
    length: f32,
}

impl Level {
    /// A quarter of it: along the side, round the corner, to the middle of the end.
    fn outline(self, side: f32, end: f32) -> Vec<Vec3> {
        const CORNERS: usize = 3;
        let Self { height, width, length } = self;
        let radius = CORNER_RADIUS.min(width);
        let corner = (0..=CORNERS).map(|i| {
            let angle = FRAC_PI_2 * i as f32 / CORNERS as f32;
            at(side * (width - radius + radius * angle.cos()), height, end * (length - radius + radius * angle.sin()))
        });
        iter::once(at(side * width, height, 0.0)).chain(corner).chain([at(0.0, height, end * length)]).collect()
    }
}

fn add_shell(b: &mut ModelBuilder) {
    const ROOF_PIECES: usize = 9;
    let walls = [WALL_BOTTOM, WHITE_TOP, STRIPE_TOP, BLUE_TOP];
    let mut levels: Vec<_> =
        walls.into_iter().map(|height| Level { height, width: HALF_WIDTH, length: HALF_LENGTH }).collect();
    levels.extend((0..=ROOF_PIECES).map(|i| {
        let angle = FRAC_PI_2 * i as f32 / ROOF_PIECES as f32;
        let length = HALF_LENGTH - DOME_LENGTH * (1.0 - angle.cos());
        Level { height: on_roof(angle, 0.0, 0.0).y, width: angle.cos() * EAVE_WIDTH, length }
    }));
    for (i, pair) in levels.windows(2).enumerate() {
        let is_tip = i + 2 == levels.len();
        let height = pair[0].height;
        for (side, end) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let (low, high) = (pair[0].outline(side, end), pair[1].outline(side, end));
            for j in 0..low.len() - 1 {
                let is_end = j == low.len() - 2;
                // Near the ridge the outline shrinks to a line.
                if is_tip && is_end && low[j].distance(low[j + 1]) < 0.01 {
                    continue;
                }
                let away = if j == 0 { 0.0 } else { end * (HALF_LENGTH - 1.0) * 2.0 };
                let outward = low[j] + low[j + 1] - at(0.0, 2.0 * height - 0.4, away);
                let color = if is_end { DARK } else { color_at(height) };
                b.face([low[j], low[j + 1], high[j + 1], high[j]], outward, color);
            }
        }
    }
}

fn add_side(b: &mut ModelBuilder, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    let patch =
        |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, radius: f32, proud: f32, color: Color| {
            b.slab_at(wall, &rounded_rect(radius, vec2(x, y), vec2(width, height)), 0.0, proud, color, true)
        };
    let window = |b: &mut ModelBuilder, x: f32, width: f32| {
        let middle = 2.495;
        let height = 0.93;
        let bar = 2.59;
        let frame = 0.045;
        patch(b, x, middle, width + 0.04, height + 0.04, 0.12, 0.008, BLACK);
        patch(b, x, middle, width, height, 0.10, 0.02, ALUMINIUM);
        let low = middle - height / 2.0 + frame;
        let high = middle + height / 2.0 - frame;
        patch(b, x, (low + bar) / 2.0, width - 2.0 * frame, bar - low, 0.05, 0.026, GLASS);
        patch(b, x, (bar + frame + high) / 2.0, width - 2.0 * frame, high - bar - frame, 0.05, 0.026, GLASS);
    };
    for i in 0..10 {
        window(b, (i as f32 - 4.5) * WINDOW_PITCH, 1.23);
    }
    // The toilets are on the left.
    if side < 0.0 {
        for end in [-1.0, 1.0] {
            window(b, end * 10.05, 0.61);
        }
    }
    for end in [-1.0, 1.0] {
        // Beside the door the wall reaches further down.
        let skirt = |b: &mut ModelBuilder, from: f32, to: f32, bottom: f32| {
            b.block(
                at(side * (HALF_WIDTH - 0.025), (bottom + WALL_BOTTOM) / 2.0, side * end * (from + to) / 2.0),
                vec3(0.05, WALL_BOTTOM - bottom, to - from),
                WHITE,
            )
        };
        skirt(b, 10.62, DOOR_FROM, 0.74);
        skirt(b, DOOR_TO, HALF_LENGTH - CORNER_RADIUS, 0.72);
        let door = end * (DOOR_FROM + DOOR_TO) / 2.0;
        let top = 3.04;
        let middle = (top + DOOR_BOTTOM) / 2.0;
        patch(b, door, middle, DOOR_TO - DOOR_FROM + 0.05, top - DOOR_BOTTOM + 0.03, 0.03, 0.012, BLACK);
        patch(b, door, middle, DOOR_TO - DOOR_FROM, top - DOOR_BOTTOM, 0.03, 0.025, DARK);
        patch(b, door, 2.43, 0.40, 0.94, 0.12, 0.03, BLACK);
        patch(b, door, 2.43, 0.34, 0.88, 0.10, 0.036, GLASS);
        for spot in [-0.17, 0.17] {
            patch(b, door + spot, 1.60, 0.05, 0.18, 0.01, 0.03, BLACK);
        }
        // Gutter over the door, steps under it.
        patch(b, door, 3.09, 1.06, 0.03, 0.01, 0.05, LIGHT);
        let along = side * door;
        for (height, width) in [(0.60, 0.12), (0.36, 0.24)] {
            b.block(at(side * 1.33, height, along), vec3(width, 0.04, 0.80), UNDERFRAME);
            b.block(at(side * (1.34 + width / 2.0), height + 0.01, along), vec3(0.03, 0.05, 0.80), YELLOW);
        }
        for spot in [-0.38, 0.38] {
            b.bar(at(side * 1.30, 0.36, along + spot), at(side * 1.28, 0.90, along + spot), 0.03, UNDERFRAME);
        }
        // Handrail and door buttons at the corner.
        let rail = end * 11.79;
        b.bar(
            wall.transform_point3(vec3(rail, 1.25, 0.06)),
            wall.transform_point3(vec3(rail, 2.02, 0.06)),
            0.03,
            WHITE,
        );
        for spot in [1.25, 2.02] {
            b.bar(
                wall.transform_point3(vec3(rail, spot, 0.0)),
                wall.transform_point3(vec3(rail, spot, 0.07)),
                0.03,
                STEEL,
            );
        }
        patch(b, end * 11.83, 1.55, 0.06, 0.06, 0.025, 0.02, GREEN);
        patch(b, end * 11.83, 1.42, 0.06, 0.06, 0.025, 0.02, RED);
        // The figure 2 for the class has a frame around it.
        let mark = end * class_mark_at(side);
        patch(b, mark, 2.80, 0.32, 0.34, 0.04, 0.006, WHITE);
        patch(b, mark, 2.80, 0.29, 0.31, 0.03, 0.01, LIGHT);
        patch(b, mark, 2.42, 0.32, 0.36, 0.04, 0.006, WHITE);
        patch(b, mark, 2.42, 0.29, 0.33, 0.03, 0.01, LIGHT);
        patch(b, end * 10.45, 1.52, 0.20, 0.20, 0.02, 0.012, ALUMINIUM);
    }
    // Air intake in the middle, and the destination display under the last window.
    patch(b, 0.0, 1.36, 0.87, 0.42, 0.03, 0.012, ALUMINIUM);
    for i in 0..9 {
        patch(b, 0.0, 1.20 + i as f32 * 0.04, 0.79, 0.016, 0.004, 0.02, STEEL);
    }
    patch(b, 8.58, 1.65, 0.72, 0.40, 0.02, 0.014, ALUMINIUM);
    patch(b, 8.58, 1.65, 0.58, 0.27, 0.02, 0.022, Color::srgb(0.17, 0.14, 0.11));
}

fn class_mark_at(side: f32) -> f32 {
    if side > 0.0 { 10.03 } else { 9.46 }
}

fn add_end(b: &mut ModelBuilder, end: f32) {
    let wall = end_wall(end, HALF_LENGTH);
    let patch =
        |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, radius: f32, proud: f32, color: Color| {
            b.slab_at(wall, &rounded_rect(radius, vec2(x, y), vec2(width, height)), 0.0, proud, color, true)
        };
    // The door to the next coach, painted like the sides, with a narrow dark window.
    patch(b, 0.0, 2.10, 1.26, 1.86, 0.02, 0.01, DARK);
    patch(b, 0.0, (1.2 + WHITE_TOP) / 2.0, 0.84, WHITE_TOP - 1.2, 0.01, 0.02, WHITE);
    patch(b, 0.0, (STRIPE_TOP + 2.98) / 2.0, 0.84, 2.98 - STRIPE_TOP, 0.01, 0.02, LIGHT);
    patch(b, -0.16, 2.28, 0.18, 1.16, 0.01, 0.03, BLACK);
    patch(b, 0.24, 2.12, 0.03, 0.18, 0.01, 0.05, WHITE);
    // Footplate, folded up.
    patch(b, 0.0, 1.43, 0.92, 0.50, 0.04, 0.10, UNDERFRAME);
    // Rubber tubes around the passage; those of two coaches press against each other.
    let radius = 0.15;
    let reach = LENGTH / 2.0 - HALF_LENGTH - radius;
    for side in [-1.0, 1.0] {
        b.cylinder(
            wall.transform_point3(vec3(side * 0.74, 1.12, reach)),
            wall.transform_point3(vec3(side * 0.74, 3.02, reach)),
            radius,
            14,
            RUBBER,
        );
    }
    b.tipped_cylinder(
        wall.transform_point3(vec3(-0.95, 3.12, reach)),
        wall.transform_point3(vec3(0.95, 3.12, reach)),
        radius,
        14,
        RUBBER,
        BLACK,
        false,
    );
    patch(b, 0.0, 3.12, 1.8, 0.24, 0.02, 0.08, RUBBER);
    for side in [-1.0, 1.0] {
        b.tipped_cylinder(
            wall.transform_point3(vec3(side * 1.10, 1.52, 0.0)),
            wall.transform_point3(vec3(side * 1.10, 1.52, 0.04)),
            0.11,
            14,
            BLACK,
            Color::srgb(0.42, 0.20, 0.19),
            false,
        );
        patch(b, side * 1.10, 1.77, 0.08, 0.08, 0.005, 0.02, RED);
        // Buffers with wide plates.
        let across = 0.875;
        let height = 1.06;
        b.cylinder(
            wall.transform_point3(vec3(side * across, height, -0.35)),
            wall.transform_point3(vec3(side * across, height, 0.08)),
            0.13,
            12,
            UNDERFRAME,
        );
        b.cylinder(
            wall.transform_point3(vec3(side * across, height, 0.08)),
            wall.transform_point3(vec3(side * across, height, 0.21)),
            0.09,
            12,
            STEEL,
        );
        b.slab_at(wall, &rounded_rect(0.06, vec2(side * across, height), vec2(0.62, 0.36)), 0.20, 0.25, BLACK, true);
        // Brake hoses and the heating cable.
        for (along, low) in [(0.28, 0.52), (0.45, 0.45)] {
            b.bar(
                wall.transform_point3(vec3(side * along, 0.98, -0.02)),
                wall.transform_point3(vec3(side * along, low, 0.10)),
                0.05,
                BLACK,
            );
            b.bar(
                wall.transform_point3(vec3(side * along, low, 0.10)),
                wall.transform_point3(vec3(side * (along - 0.14), low + 0.06, 0.10)),
                0.05,
                BLACK,
            );
        }
    }
    // Headstock and coupling.
    b.block_at(moved(wall, 0.0, 1.02, -0.2), vec3(2.5, 0.32, 0.36), UNDERFRAME);
    b.block_at(moved(wall, 0.0, 1.0, 0.08), vec3(0.09, 0.18, 0.28), STEEL);
    b.bar(wall.transform_point3(vec3(0.0, 0.96, 0.14)), wall.transform_point3(vec3(0.0, 0.50, 0.10)), 0.07, STEEL);
}

fn add_roof(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            // Louvres over the doors.
            for i in 0..5 {
                let angle = 0.42 + i as f32 * 0.09;
                let inner = on_roof(angle, 10.02 * end, 0.02);
                let outer = on_roof(angle, 10.58 * end, 0.02);
                b.bar(inner.with_x(side * inner.x), outer.with_x(side * outer.x), 0.05, BLACK);
            }
        }
    }
    for end in [-1.0, 1.0] {
        b.cylinder(
            at(0.0, ROOF_TOP - 0.05, end * 10.95),
            at(0.0, ROOF_TOP + 0.08, end * 10.95),
            0.28,
            16,
            DARK.lightened(0.15),
        );
    }
    for along in [-6.0, 0.0, 6.0] {
        b.block(at(0.0, ROOF_TOP + 0.01, along), vec3(0.5, 0.08, 0.45), DARK.lightened(0.15));
    }
}

fn add_underframe(b: &mut ModelBuilder) {
    // Closes the body from below.
    b.block(at(0.0, WALL_BOTTOM - 0.02, 0.0), vec3(2.7, 0.08, 2.0 * HALF_LENGTH - 0.3), UNDERFRAME);
    for side in [-1.0, 1.0] {
        let wall = side_wall(side, HALF_WIDTH);
        let equipment = |b: &mut ModelBuilder, from: f32, to: f32, bottom: f32| {
            let size = vec3(to - from, WALL_BOTTOM - 0.03 - bottom, 0.95);
            b.block_at(moved(wall, (from + to) / 2.0, bottom + size.y / 2.0, -0.62), size, UNDERFRAME);
            // Lids.
            let lids = round_to_int(size.x / 0.75).max(1);
            for i in 0..lids {
                b.slab_at(
                    wall,
                    &rounded_rect(
                        0.02,
                        vec2(from + size.x * (i as f32 + 0.5) / lids as f32, bottom + size.y / 2.0),
                        vec2(size.x / lids as f32 - 0.08, size.y - 0.10),
                    ),
                    -0.16,
                    -0.13,
                    UNDERFRAME.lightened(0.08),
                    true,
                );
            }
        };
        equipment(b, -5.61, -4.39, 0.45);
        equipment(b, -4.09, -1.91, 0.45);
        equipment(b, -0.48, 0.64, 0.36);
        equipment(b, 3.79, 4.31, 0.50);
        equipment(b, 4.59, 6.42, 0.50);
        // Air tank.
        b.cylinder(
            wall.transform_point3(vec3(1.75, 0.70, -0.45)),
            wall.transform_point3(vec3(3.0, 0.70, -0.45)),
            0.2,
            14,
            UNDERFRAME.lightened(0.05),
        );
    }
}

fn build_bogie(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        // The frame is lower in the middle, where the body rests on it.
        b.block(at(side * 1.05, 0.80, 0.0), vec3(0.16, 0.16, 3.3), UNDERFRAME);
        b.block(at(side * 1.08, 0.40, 0.0), vec3(0.20, 0.10, 1.05), UNDERFRAME);
        for end in [-1.0, 1.0] {
            b.bar(at(side * 1.08, 0.40, 0.5 * end), at(side * 1.08, 0.76, 0.56 * end), 0.08, UNDERFRAME);
        }
        b.cylinder(at(side * 1.08, 0.44, 0.0), at(side * 1.08, 0.72, 0.0), 0.20, 14, STEEL);
        b.cylinder(at(side * 1.08, 0.55, 0.0), at(side * 1.08, 0.61, 0.0), 0.24, 14, UNDERFRAME);
        // Damper.
        b.cylinder(at(side * 1.20, 0.45, 0.36), at(side * 1.20, 0.92, 0.30), 0.05, 8, STEEL);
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
                WHEEL_RADIUS - 0.07,
                24,
                UNDERFRAME,
            );
            // Axle box between two coil springs on a cradle.
            b.block(at(side * 1.06, 0.34, along), vec3(0.20, 0.07, 0.78), UNDERFRAME);
            b.tipped_cylinder(
                at(side * 0.95, WHEEL_RADIUS, along),
                at(side * 1.20, WHEEL_RADIUS, along),
                0.13,
                12,
                UNDERFRAME.lightened(0.08),
                STEEL,
                false,
            );
            for spring in [-0.27, 0.27] {
                for coil in 0..4 {
                    b.cylinder(
                        at(side * 1.06, 0.39 + coil as f32 * 0.09, along + spring),
                        at(side * 1.06, 0.44 + coil as f32 * 0.09, along + spring),
                        0.11,
                        10,
                        STEEL,
                    );
                }
            }
        }
    }
    for axle in [-1.0, 1.0] {
        let along = axle * AXLE_SPACING / 2.0;
        b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, along), at(WHEEL_CENTRE, WHEEL_RADIUS, along), 0.08, 12, STEEL);
        // Brake discs.
        for side in [-1.0, 1.0] {
            b.cylinder(
                at(side * 0.35 - 0.05, WHEEL_RADIUS, along),
                at(side * 0.35 + 0.05, WHEEL_RADIUS, along),
                0.31,
                16,
                STEEL,
            );
        }
    }
    b.block(at(0.0, 0.74, 0.0), vec3(2.0, 0.22, 0.5), UNDERFRAME);
}

fn add_text(b: &mut ModelBuilder) {
    const NARROW: Style = Style::narrow(0.85);
    for side in [-1.0, 1.0] {
        let on_wall = |x: f32, y: f32| moved(side_wall(side, HALF_WIDTH), x, y, 0.03);
        b.picture(on_wall(-7.59, 1.47), Picture::CeskeDrahy, 0.54, DARK);
        b.write(on_wall(-7.24, 1.50), "České dráhy", 0.27, DARK, NARROW.left());
        b.write(on_wall(-7.24, 1.28), "Národní dopravce", 0.10, DARK, NARROW.left());
        let number = "CZ - ČD  61 54 20 - 70 019 - 2  Bpee²³⁷";
        b.write(on_wall(-5.41, 1.10), number, 0.12, DARK, Style::USUAL.left());
        for end in [-1.0, 1.0] {
            let mark = end * class_mark_at(side);
            b.write(on_wall(mark, 2.80), "2", 0.27, Color::WHITE, NARROW);
            b.write(on_wall(mark, 2.42), "11–78", 0.085, Color::WHITE, NARROW);
        }
    }
}
