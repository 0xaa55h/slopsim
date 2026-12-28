//! The body of an electric locomotive that gets narrower towards its rounded ends. A place around a quarter of it is
//! one number: metres along the wall up to the seam of the cab, then one unit each for the narrowing wall, for the
//! corner, and for the end up to its middle.

use super::electric_parts::BLACK;
use crate::model_builder::{ModelBuilder, at};
use bevy::color::Color;
use glam::{Vec2, Vec3, vec2};
use sim::math::{ceil_to_int, lerp};
use std::f32::consts::FRAC_PI_2;

const CORNER_DEPTH: f32 = 0.22;
const BOW: f32 = 0.04;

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

pub const fn level(height: f32, width: f32, length: f32, corner: f32, flat: f32) -> Level {
    Level { height, width, length, corner, flat }
}

/// The ends of a class of locomotives.
pub struct CabShell {
    /// Where the wall begins to narrow, in metres from the middle.
    pub seam: f32,
    /// The seam leans back above this height.
    pub upright_to: f32,
    /// From the bottom up.
    pub levels: &'static [Level],
}

impl CabShell {
    pub const fn corner(&self) -> f32 {
        self.seam + 1.0
    }

    pub const fn flat(&self) -> f32 {
        self.seam + 2.0
    }

    pub const fn middle(&self) -> f32 {
        self.seam + 3.0
    }

    /// The places at which the body is cut into flat faces.
    pub fn knots(&self) -> [f32; 12] {
        let (seam, corner, flat) = (self.seam, self.corner(), self.flat());
        [
            0.0,
            seam,
            seam + 0.33,
            seam + 0.67,
            corner,
            corner + 0.25,
            corner + 0.5,
            corner + 0.75,
            flat,
            flat + 0.33,
            flat + 0.67,
            self.middle(),
        ]
    }

    pub fn level_at(&self, height: f32) -> Level {
        let above = self.levels.iter().skip(1).position(|level| height <= level.height);
        let Some(i) = above else { return self.levels[self.levels.len() - 1] };
        let (low, high) = (self.levels[i], self.levels[i + 1]);
        let t = ((height - low.height) / (high.height - low.height)).max(0.0);
        let between = |part: fn(Level) -> f32| lerp(part(low), part(high), t);
        level(height, between(|l| l.width), between(|l| l.length), between(|l| l.corner), between(|l| l.flat))
    }

    /// Where the wall begins to narrow; the seam of the cab leans back near the roof.
    fn seam_at(&self, height: f32) -> f32 {
        self.seam - 0.28 * f32::max(0.0, height - self.upright_to)
    }

    fn depth_at(&self, level: Level) -> f32 {
        f32::min(CORNER_DEPTH, (level.length - self.seam_at(level.height)) / 2.0)
    }

    /// The point at a place around the body, so many metres above the paint.
    pub fn point(&self, side: f32, end: f32, height: f32, around: f32, proud: f32) -> Vec3 {
        let level = self.level_at(height);
        let seam = self.seam_at(height);
        let depth = self.depth_at(level);
        if around <= self.seam {
            return at(side * (level.width + proud), height, end * around * seam / self.seam);
        }
        if around <= self.corner() {
            let t = around - self.seam;
            return at(
                side * (level.width - (level.width - level.corner) * f32::powf(t, 1.6) + proud),
                height,
                end * lerp(seam, level.length - depth, t),
            );
        }
        if around <= self.flat() {
            let (sin, cos) = ((around - self.corner()) * FRAC_PI_2).sin_cos();
            return at(
                side * (level.flat + (level.corner - level.flat + proud) * cos),
                height,
                end * (level.length - depth + (depth - BOW + proud) * sin),
            );
        }
        let across = self.middle() - around;
        at(side * level.flat * across, height, end * (level.length - BOW * across * across + proud))
    }

    /// The place at a distance from the middle of the locomotive.
    pub fn place_along(&self, height: f32, along: f32) -> f32 {
        let level = self.level_at(height);
        let seam = self.seam_at(height);
        let depth = self.depth_at(level);
        let corner = level.length - depth;
        if along <= seam {
            along * self.seam / seam
        } else if along <= corner {
            self.seam + (along - seam) / (corner - seam)
        } else {
            self.corner() + ((along - corner) / (depth - BOW)).min(1.0).asin() / FRAC_PI_2
        }
    }

    /// The place at a distance from the middle of the end.
    pub fn place_across(&self, height: f32, across: f32) -> f32 {
        let level = self.level_at(height);
        if across <= level.flat {
            self.middle() - across / level.flat
        } else {
            self.corner() + ((across - level.flat) / (level.corner - level.flat)).min(1.0).acos() / FRAC_PI_2
        }
    }

    /// Paints a quarter of the body between two heights, at each from one place around it to another. The step is
    /// how high its rows are: a slanted edge that crosses a bend needs low ones, or it cuts below the surface.
    pub fn fill(
        &self,
        b: &mut ModelBuilder,
        (side, end): (f32, f32),
        (bottom, top): (f32, f32),
        range: impl Fn(f32) -> (f32, f32),
        color: Color,
        proud: f32,
        step: f32,
    ) {
        let mut heights: Vec<f32> = self.levels.iter().map(|l| l.height).filter(|h| *h > bottom && *h < top).collect();
        let pieces = ceil_to_int((top - bottom) / step).max(1);
        heights.extend((0..=pieces).map(|i| lerp(bottom, top, i as f32 / pieces as f32)));
        heights.sort_by(f32::total_cmp);
        for (&low, &high) in heights.iter().zip(&heights[1..]) {
            if high - low < 0.00001 {
                continue;
            }
            let cut = |knot: f32, (from, to): (f32, f32)| knot.clamp(from, to.max(from));
            let (low_range, high_range) = (range(low), range(high));
            for knots in self.knots().windows(2) {
                let (from, to) = (cut(knots[0], low_range), cut(knots[1], low_range));
                let (high_from, high_to) = (cut(knots[0], high_range), cut(knots[1], high_range));
                if to - from < 0.0005 && high_to - high_from < 0.0005 {
                    continue;
                }
                let point = |height: f32, around: f32| self.point(side, end, height, around, proud);
                let corners = [point(low, from), point(low, to), point(high, high_to), point(high, high_from)];
                let (height, around) = ((low + high) / 2.0, (from + to + high_from + high_to) / 4.0);
                let outward = self.point(side, end, height, around, 1.0) - self.point(side, end, height, around, 0.0);
                b.face(corners, outward, color);
            }
        }
    }

    /// A place on an end, metres right of its middle.
    pub fn on_end(&self, end: f32, right: f32, height: f32, proud: f32) -> Vec3 {
        self.point(if right < 0.0 { -1.0 } else { 1.0 }, end, height, self.place_across(height, right.abs()), proud)
    }

    /// A patch on an end between four corners (metres right, height), in order around its edge from the lower left one.
    pub fn patch_end(&self, b: &mut ModelBuilder, end: f32, corners: [Vec2; 4], color: Color, proud: f32, pieces: i32) {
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
                    self.on_end(end, p.x, p.y, proud)
                };
                let corners = [point(here, from), point(next, from), point(next, to), point(here, to)];
                b.face(corners, at(0.0, 0.3, end), color);
            }
        }
    }

    /// The same for an upright rectangle.
    pub fn panel_on_end(
        &self,
        b: &mut ModelBuilder,
        end: f32,
        (left, right): (f32, f32),
        (bottom, top): (f32, f32),
        color: Color,
        proud: f32,
    ) {
        let corners = [vec2(left, bottom), vec2(right, bottom), vec2(right, top), vec2(left, top)];
        self.patch_end(b, end, corners, color, proud, 4);
    }

    /// The top of the roof over a quarter of a cab, and its back wall above the lower roof behind it.
    pub fn close_cab(&self, b: &mut ModelBuilder, (side, end): (f32, f32), room_end: f32, wall_top: f32, color: Color) {
        let top = self.levels[self.levels.len() - 1].height;
        for knots in self.knots().windows(2) {
            let [near, far] = [knots[0].max(room_end), knots[1]].map(|k| self.point(side, end, top, k, 0.0));
            b.face([near.with_x(0.0), near, far, far.with_x(0.0)], Vec3::Y, color);
        }
        for (low, high) in self.levels.iter().zip(&self.levels[1..]).filter(|(low, _)| low.height >= wall_top) {
            b.face(
                [
                    at(0.0, low.height, end * room_end),
                    at(side * low.width, low.height, end * room_end),
                    at(side * high.width, high.height, end * room_end),
                    at(0.0, high.height, end * room_end),
                ],
                at(0.0, 0.0, -end),
                BLACK,
            );
        }
    }
}

/// Reads an edge given as points (metres from the middle, height) at a height.
pub fn edge_at(edge: &[Vec2], height: f32) -> f32 {
    for i in 0..edge.len() - 1 {
        if height >= edge[i + 1].y {
            return lerp(
                edge[i].x,
                edge[i + 1].x,
                f32::clamp((edge[i].y - height) / (edge[i].y - edge[i + 1].y), 0.0, 1.0),
            );
        }
    }
    edge[edge.len() - 1].x
}
