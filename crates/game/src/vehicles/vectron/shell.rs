//! The body, which gets narrower towards its rounded ends. A place around a quarter of it is one number:
//! metres along the wall up to the seam of the cab, then one unit each for the narrowing wall, for the
//! corner, and for the end up to its middle.

use crate::model_builder::{ModelBuilder, at};
use bevy::color::Color;
use glam::{Vec2, Vec3, vec2};
use sim::math::{ceil_to_int, lerp};
use std::f32::consts::FRAC_PI_2;

use super::{CAB_SEAM, FRAME_BOTTOM, FRAME_TOP, GLASS_BOTTOM, GLASS_TOP, ROOF_TOP, WALL_TOP};

const CORNER_DEPTH: f32 = 0.22;
const BOW: f32 = 0.04;

pub const NARROWING: f32 = CAB_SEAM;
pub const CORNER: f32 = CAB_SEAM + 1.0;
pub const FLAT: f32 = CAB_SEAM + 2.0;
pub const MIDDLE: f32 = CAB_SEAM + 3.0;
pub const KNOTS: [f32; 12] = [
    0.0,
    NARROWING,
    NARROWING + 0.33,
    NARROWING + 0.67,
    CORNER,
    CORNER + 0.25,
    CORNER + 0.5,
    CORNER + 0.75,
    FLAT,
    FLAT + 0.33,
    FLAT + 0.67,
    MIDDLE,
];

/// The outline of the body at a height.
#[derive(Clone, Copy)]
pub struct Level {
    pub height: f32,
    /// Half width of the wall.
    pub width: f32,
    /// Half length.
    pub length: f32,
    /// Half width where the corner begins.
    corner: f32,
    /// Half width of the flat of the end.
    flat: f32,
}

const fn level(height: f32, width: f32, length: f32, corner: f32, flat: f32) -> Level {
    Level { height, width, length, corner, flat }
}

pub const SHAPE: [Level; 16] = [
    level(FRAME_BOTTOM, 1.465, 8.96, 1.27, 1.06),
    level(FRAME_TOP, 1.47, 8.96, 1.28, 1.06),
    level(1.55, 1.47, 8.99, 1.29, 1.06),
    level(1.81, 1.47, 9.04, 1.31, 1.06),
    level(2.11, 1.47, 9.08, 1.32, 1.07),
    level(2.36, 1.47, 9.08, 1.32, 1.07),
    level(GLASS_BOTTOM, 1.47, 9.03, 1.31, 1.07),
    level(2.71, 1.47, 8.96, 1.29, 1.07),
    level(2.86, 1.47, 8.90, 1.28, 1.07),
    level(3.16, 1.47, 8.78, 1.25, 1.07),
    level(WALL_TOP, 1.455, 8.70, 1.22, 1.07),
    level(GLASS_TOP, 1.42, 8.63, 1.18, 1.06),
    level(3.55, 1.31, 8.54, 1.11, 0.98),
    level(3.65, 1.20, 8.44, 1.03, 0.92),
    level(3.75, 1.05, 8.28, 0.92, 0.81),
    level(ROOF_TOP, 0.88, 8.10, 0.80, 0.70),
];

pub fn level_at(height: f32) -> Level {
    let above = SHAPE.iter().skip(1).position(|level| height <= level.height);
    let Some(i) = above else { return SHAPE[SHAPE.len() - 1] };
    let (low, high) = (SHAPE[i], SHAPE[i + 1]);
    let t = ((height - low.height) / (high.height - low.height)).max(0.0);
    let between = |part: fn(Level) -> f32| lerp(part(low), part(high), t);
    level(height, between(|l| l.width), between(|l| l.length), between(|l| l.corner), between(|l| l.flat))
}

/// Where the wall begins to narrow; the seam of the cab leans back near the roof.
fn seam_at(height: f32) -> f32 {
    CAB_SEAM - 0.28 * f32::max(0.0, height - 3.36)
}

fn depth_at(level: Level) -> f32 {
    f32::min(CORNER_DEPTH, (level.length - seam_at(level.height)) / 2.0)
}

/// The point at a place around the body, so many metres above the paint.
pub fn shell(side: f32, end: f32, height: f32, around: f32, proud: f32) -> Vec3 {
    let level = level_at(height);
    let seam = seam_at(height);
    let depth = depth_at(level);
    if around <= NARROWING {
        return at(side * (level.width + proud), height, end * around * seam / NARROWING);
    }
    if around <= CORNER {
        let t = around - NARROWING;
        return at(
            side * (level.width - (level.width - level.corner) * f32::powf(t, 1.6) + proud),
            height,
            end * lerp(seam, level.length - depth, t),
        );
    }
    if around <= FLAT {
        let (sin, cos) = ((around - CORNER) * FRAC_PI_2).sin_cos();
        return at(
            side * (level.flat + (level.corner - level.flat + proud) * cos),
            height,
            end * (level.length - depth + (depth - BOW + proud) * sin),
        );
    }
    let across = MIDDLE - around;
    at(side * level.flat * across, height, end * (level.length - BOW * across * across + proud))
}

/// The place at a distance from the middle of the locomotive.
pub fn place_along(height: f32, along: f32) -> f32 {
    let level = level_at(height);
    let seam = seam_at(height);
    let depth = depth_at(level);
    let corner = level.length - depth;
    if along <= seam {
        along * NARROWING / seam
    } else if along <= corner {
        NARROWING + (along - seam) / (corner - seam)
    } else {
        CORNER + ((along - corner) / (depth - BOW)).min(1.0).asin() / FRAC_PI_2
    }
}

/// The place at a distance from the middle of the end.
pub fn place_across(height: f32, across: f32) -> f32 {
    let level = level_at(height);
    if across <= level.flat {
        MIDDLE - across / level.flat
    } else {
        CORNER + ((across - level.flat) / (level.corner - level.flat)).min(1.0).acos() / FRAC_PI_2
    }
}

/// Paints a quarter of the body between two heights, at each from one place around it to another. The step is
/// how high its rows are: a slanted edge that crosses a bend needs low ones, or it cuts below the surface.
pub fn fill(
    b: &mut ModelBuilder,
    (side, end): (f32, f32),
    (bottom, top): (f32, f32),
    range: impl Fn(f32) -> (f32, f32),
    color: Color,
    proud: f32,
    step: f32,
) {
    let mut heights: Vec<f32> = SHAPE.iter().map(|l| l.height).filter(|h| *h > bottom && *h < top).collect();
    let pieces = ceil_to_int((top - bottom) / step).max(1);
    heights.extend((0..=pieces).map(|i| lerp(bottom, top, i as f32 / pieces as f32)));
    heights.sort_by(f32::total_cmp);
    for (&low, &high) in heights.iter().zip(&heights[1..]) {
        if high - low < 0.00001 {
            continue;
        }
        let cut = |knot: f32, (from, to): (f32, f32)| knot.clamp(from, to.max(from));
        let (low_range, high_range) = (range(low), range(high));
        for knots in KNOTS.windows(2) {
            let (from, to) = (cut(knots[0], low_range), cut(knots[1], low_range));
            let (high_from, high_to) = (cut(knots[0], high_range), cut(knots[1], high_range));
            if to - from < 0.0005 && high_to - high_from < 0.0005 {
                continue;
            }
            let point = |height: f32, around: f32| shell(side, end, height, around, proud);
            let corners = [point(low, from), point(low, to), point(high, high_to), point(high, high_from)];
            let (height, around) = ((low + high) / 2.0, (from + to + high_from + high_to) / 4.0);
            let outward = shell(side, end, height, around, 1.0) - shell(side, end, height, around, 0.0);
            b.face(corners, outward, color);
        }
    }
}

/// A place on an end, metres right of its middle.
pub fn on_end(end: f32, right: f32, height: f32, proud: f32) -> Vec3 {
    shell(if right < 0.0 { -1.0 } else { 1.0 }, end, height, place_across(height, right.abs()), proud)
}

/// A patch on an end between four corners (metres right, height), in order around its edge from the lower left one.
pub fn patch_end(b: &mut ModelBuilder, end: f32, corners: [Vec2; 4], color: Color, proud: f32, pieces: i32) {
    let [low_left, low_right, high_right, high_left] = corners;
    // Upright strips, as the end is bowed; cut where it bends, as it leans back.
    for i in 0..pieces {
        let [here, next] = [i, i + 1].map(|i| {
            let share = i as f32 / pieces as f32;
            (low_left.lerp(low_right, share), high_left.lerp(high_right, share))
        });
        let rows = ceil_to_int((here.1.y - here.0.y) / 0.12).max(1);
        for j in 0..rows {
            let [from, to] = [j, j + 1].map(|j| j as f32 / rows as f32);
            let point = |(low, high): (Vec2, Vec2), up: f32| {
                let p = low.lerp(high, up);
                on_end(end, p.x, p.y, proud)
            };
            let corners = [point(here, from), point(next, from), point(next, to), point(here, to)];
            b.face(corners, at(0.0, 0.3, end), color);
        }
    }
}

/// The same for an upright rectangle.
pub fn panel_on_end(
    b: &mut ModelBuilder,
    end: f32,
    (left, right): (f32, f32),
    (bottom, top): (f32, f32),
    color: Color,
    proud: f32,
) {
    let corners = [vec2(left, bottom), vec2(right, bottom), vec2(right, top), vec2(left, top)];
    patch_end(b, end, corners, color, proud, 4);
}
