//! Coaches of the classic kind, with a rounded roof, doors at their ends and rubber tubes around the passage. Heights
//! are above the rail top. What differs between them is in `looks.rs`.

mod looks;

use super::VehicleModel;
use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, moved, rounded_rect, side_wall};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Vec3, vec2, vec3};
use sim::math::round_to_int;
use std::f32::consts::FRAC_PI_2;
use std::iter;
use std::sync::LazyLock;

pub use looks::Livery;

const WHEEL_RADIUS: f32 = 0.46;
const WHEEL_CENTRE: f32 = 0.75;
/// How far the buffers and tubes reach beyond the body.
const REACH: f32 = 0.25;
const HALF_WIDTH: f32 = 1.41;
const WALL_BOTTOM: f32 = 0.98;
const ROOF_TOP: f32 = 4.05;
const EAVE_WIDTH: f32 = 1.385;
/// How far the roof slopes down to the ends, and how round the corners are.
const DOME_LENGTH: f32 = 0.75;
const CORNER_RADIUS: f32 = 0.15;
const WHITE: Color = Color::srgb(0.84, 0.86, 0.88);
const BLACK: Color = Color::srgb(0.09, 0.09, 0.10);
const RUBBER: Color = Color::srgb(0.13, 0.13, 0.14);
const UNDERFRAME: Color = Color::srgb(0.19, 0.19, 0.20);
const STEEL: Color = Color::srgb(0.40, 0.40, 0.41);
const GLASS: Color = Color::srgb(0.15, 0.19, 0.21);
const YELLOW: Color = Color::srgb(0.95, 0.75, 0.12);
const RED: Color = Color::srgb(0.85, 0.12, 0.10);

/// A type of coach in its colours. Places along a side are metres to the right of its middle, for someone who looks
/// at it; both sides look alike.
struct Look {
    /// Over the buffers.
    length: f32,
    /// Where the roof begins.
    eave: f32,
    /// The colours of the walls from the bottom up, each with the height it reaches. The last one reaches the eave.
    bands: &'static [(f32, Color)],
    roof: Color,
    end: Color,
    /// Of the door to the next coach, the lower part first.
    passage: [Color; 2],
    /// What hangs down beside the doors.
    apron: Color,
    door: Door,
    /// For the right side (1) or the left one (-1).
    windows: fn(f32) -> Vec<Window>,
    window_frame: Color,
    /// Everything else on a side.
    details: fn(&mut ModelBuilder, f32),
    /// What hangs under the floor on a side.
    equipment: fn(&mut ModelBuilder, f32),
}

struct Door {
    /// From the middle of the coach.
    from: f32,
    to: f32,
    bottom: f32,
    /// The lower and the upper colour, and where they meet.
    colors: [Color; 2],
    divide: f32,
    gutter: Color,
    handrail: Option<Color>,
}

#[derive(Clone, Copy)]
struct Window {
    along: f32,
    middle: f32,
    width: f32,
    height: f32,
    /// How high the bar is that divides it, if there is one.
    bar: Option<f32>,
}

impl Look {
    /// Half the length of the body.
    fn half(&self) -> f32 {
        self.length / 2.0 - REACH
    }

    fn color_at(&self, height: f32) -> Color {
        self.bands.iter().find(|(top, _)| height < *top).map_or(self.roof, |(_, color)| *color)
    }

    /// A place on the roof: up from the eave by an angle, at a distance along the coach.
    fn on_roof(&self, angle: f32, along: f32, proud: f32) -> Vec3 {
        let rise = ROOF_TOP - self.eave;
        at(f32::cos(angle) * (EAVE_WIDTH + proud), self.eave + f32::sin(angle) * (rise + proud), along)
    }
}

fn build_body(b: &mut ModelBuilder, look: &Look) {
    add_shell(b, look);
    for side in [-1.0, 1.0] {
        add_side(b, look, side);
        (look.details)(b, side);
        (look.equipment)(b, side);
    }
    for end in [-1.0, 1.0] {
        add_end(b, look, end);
    }
    add_roof(b, look);
    // Closes the body from below.
    b.block(at(0.0, WALL_BOTTOM - 0.02, 0.0), vec3(2.7, 0.08, 2.0 * look.half() - 0.3), UNDERFRAME);
}

pub fn build(livery: Livery) -> VehicleModel {
    static BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, 2.5)));
    static LONGER_BOGIE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(|b| build_bogie(b, 2.6)));
    let bogie = if livery.is_from_bautzen() { &LONGER_BOGIE } else { &BOGIE };
    let body = ModelBuilder::make(|b| build_body(b, &livery.look()));
    VehicleModel { body, bogie, pantograph: None, load: None }
}

/// Something flat on a side: its middle, its size and how far it stands out.
fn patch(
    b: &mut ModelBuilder,
    side: f32,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    radius: f32,
    proud: f32,
    color: Color,
) {
    let outline = rounded_rect(radius, vec2(x, y), vec2(width, height));
    b.slab_at(side_wall(side, HALF_WIDTH), &outline, 0.0, proud, color, true);
}

/// A place for writing on a side.
fn on_wall(side: f32, x: f32, y: f32) -> glam::Affine3A {
    moved(side_wall(side, HALF_WIDTH), x, y, 0.03)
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

fn add_shell(b: &mut ModelBuilder, look: &Look) {
    const ROOF_PIECES: usize = 9;
    let half = look.half();
    let tops = look.bands.iter().map(|(top, _)| *top).filter(|top| *top < look.eave);
    let walls = iter::once(WALL_BOTTOM).chain(tops);
    let mut levels: Vec<_> = walls.map(|height| Level { height, width: HALF_WIDTH, length: half }).collect();
    levels.extend((0..=ROOF_PIECES).map(|i| {
        let angle = FRAC_PI_2 * i as f32 / ROOF_PIECES as f32;
        let length = half - DOME_LENGTH * (1.0 - angle.cos());
        Level { height: look.on_roof(angle, 0.0, 0.0).y, width: angle.cos() * EAVE_WIDTH, length }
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
                let away = if j == 0 { 0.0 } else { end * (half - 1.0) * 2.0 };
                let outward = low[j] + low[j + 1] - at(0.0, 2.0 * height - 0.4, away);
                let color = if is_end { look.end } else { look.color_at(height) };
                b.face([low[j], low[j + 1], high[j + 1], high[j]], outward, color);
            }
        }
    }
}

fn add_side(b: &mut ModelBuilder, look: &Look, side: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    for Window { along: x, middle, width, height, bar } in (look.windows)(side) {
        let frame = 0.045;
        patch(b, side, (x, middle), (width + 0.04, height + 0.04), 0.12, 0.008, BLACK);
        patch(b, side, (x, middle), (width, height), 0.10, 0.02, look.window_frame);
        let low = middle - height / 2.0 + frame;
        let high = middle + height / 2.0 - frame;
        let mut pane = |from: f32, to: f32| {
            patch(b, side, (x, (from + to) / 2.0), (width - 2.0 * frame, to - from), 0.05, 0.026, GLASS)
        };
        match bar {
            Some(bar) => {
                pane(low, bar);
                pane(bar + frame, high);
            }
            None => pane(low, high),
        }
    }
    let Door { from, to, bottom, colors: [lower, upper], divide, gutter, handrail } = look.door;
    for end in [-1.0, 1.0] {
        // Beside the door the wall reaches further down.
        let mut apron = |from: f32, to: f32, bottom: f32| {
            b.block(
                at(side * (HALF_WIDTH - 0.025), (bottom + WALL_BOTTOM) / 2.0, side * end * (from + to) / 2.0),
                vec3(0.05, WALL_BOTTOM - bottom, to - from),
                look.apron,
            )
        };
        apron(from - 0.18, from, 0.74);
        apron(to, look.half() - CORNER_RADIUS, 0.72);
        let door = end * (from + to) / 2.0;
        let top = 3.04;
        let middle = (top + bottom) / 2.0;
        patch(b, side, (door, middle), (to - from + 0.05, top - bottom + 0.03), 0.03, 0.012, BLACK);
        patch(b, side, (door, middle), (to - from, top - bottom), 0.03, 0.025, lower);
        if upper != lower {
            patch(b, side, (door, (divide + top) / 2.0), (to - from - 0.01, top - divide - 0.005), 0.005, 0.028, upper);
        }
        patch(b, side, (door, 2.43), (0.40, 0.94), 0.12, 0.031, BLACK);
        patch(b, side, (door, 2.43), (0.34, 0.88), 0.10, 0.036, GLASS);
        // Gutter over the door, steps under it.
        patch(b, side, (door, 3.09), (1.06, 0.03), 0.01, 0.05, gutter);
        let along = side * door;
        for (height, width) in [(0.60, 0.12), (0.36, 0.24)] {
            b.block(at(side * 1.33, height, along), vec3(width, 0.04, 0.80), UNDERFRAME);
            b.block(at(side * (1.34 + width / 2.0), height + 0.01, along), vec3(0.03, 0.05, 0.80), YELLOW);
        }
        for spot in [-0.38, 0.38] {
            b.bar(at(side * 1.30, 0.36, along + spot), at(side * 1.28, 0.90, along + spot), 0.03, UNDERFRAME);
        }
        if let Some(color) = handrail {
            let place = |height: f32, out: f32| wall.transform_point3(vec3(end * (look.half() - 0.21), height, out));
            b.bar(place(1.25, 0.06), place(2.02, 0.06), 0.03, color);
            for height in [1.25, 2.02] {
                b.bar(place(height, 0.0), place(height, 0.07), 0.03, STEEL);
            }
        }
    }
}

fn add_end(b: &mut ModelBuilder, look: &Look, end: f32) {
    let wall = end_wall(end, look.half());
    let patch =
        |b: &mut ModelBuilder, x: f32, y: f32, width: f32, height: f32, radius: f32, proud: f32, color: Color| {
            b.slab_at(wall, &rounded_rect(radius, vec2(x, y), vec2(width, height)), 0.0, proud, color, true)
        };
    // The door to the next coach, painted like the sides, with a narrow dark window.
    let [lower, upper] = look.passage;
    let (low, high) = (look.bands[0].0, look.bands[look.bands.len().saturating_sub(3)].0);
    patch(b, 0.0, 2.10, 1.26, 1.86, 0.02, 0.01, look.end);
    patch(b, 0.0, (1.2 + low) / 2.0, 0.84, low - 1.2, 0.01, 0.02, lower);
    patch(b, 0.0, (high + 2.98) / 2.0, 0.84, 2.98 - high, 0.01, 0.02, upper);
    patch(b, -0.16, 2.28, 0.18, 1.16, 0.01, 0.03, BLACK);
    patch(b, 0.24, 2.12, 0.03, 0.18, 0.01, 0.05, WHITE);
    // Footplate, folded up.
    patch(b, 0.0, 1.43, 0.92, 0.50, 0.04, 0.10, UNDERFRAME);
    // Rubber tubes around the passage; those of two coaches press against each other.
    let radius = 0.15;
    let reach = REACH - radius;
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

fn add_roof(b: &mut ModelBuilder, look: &Look) {
    let half = look.half();
    let raised = look.roof.lightened(0.15);
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            // Louvres over the doors.
            for i in 0..5 {
                let angle = 0.42 + i as f32 * 0.09;
                let inner = look.on_roof(angle, end * (half - 1.98), 0.02);
                let outer = look.on_roof(angle, end * (half - 1.42), 0.02);
                b.bar(inner.with_x(side * inner.x), outer.with_x(side * outer.x), 0.05, BLACK);
            }
        }
    }
    for end in [-1.0, 1.0] {
        b.cylinder(
            at(0.0, ROOF_TOP - 0.05, end * (half - 1.05)),
            at(0.0, ROOF_TOP + 0.08, end * (half - 1.05)),
            0.28,
            16,
            raised,
        );
    }
    for along in [-6.0, 0.0, 6.0] {
        b.block(at(0.0, ROOF_TOP + 0.01, along), vec3(0.5, 0.08, 0.45), raised);
    }
}

/// Boxes from one place along a side to another, down to a height, and an air tank.
fn add_boxes(b: &mut ModelBuilder, side: f32, boxes: &[(f32, f32, f32)], tank: f32) {
    let wall = side_wall(side, HALF_WIDTH);
    for &(from, to, bottom) in boxes {
        let size = vec3(to - from, WALL_BOTTOM - 0.03 - bottom, 0.95);
        b.block_at(moved(wall, (from + to) / 2.0, bottom + size.y / 2.0, -0.62), size, UNDERFRAME);
        let lids = round_to_int(size.x / 0.75).max(1);
        for i in 0..lids {
            let middle = vec2(from + size.x * (i as f32 + 0.5) / lids as f32, bottom + size.y / 2.0);
            let lid = rounded_rect(0.02, middle, vec2(size.x / lids as f32 - 0.08, size.y - 0.10));
            b.slab_at(wall, &lid, -0.16, -0.13, UNDERFRAME.lightened(0.08), true);
        }
    }
    let [from, to] = [-0.625, 0.625].map(|x| wall.transform_point3(vec3(tank + x, 0.70, -0.45)));
    b.cylinder(from, to, 0.2, 14, UNDERFRAME.lightened(0.05));
}

fn build_bogie(b: &mut ModelBuilder, axle_spacing: f32) {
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
            let along = axle * axle_spacing / 2.0;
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
        let along = axle * axle_spacing / 2.0;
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
