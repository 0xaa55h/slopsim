//! The outside of a light railcar on two axles: straight sides, an arched roof and ends that are bowed and lean.

use crate::model::Model;
use crate::model_builder::{ModelBuilder, at, end_wall, rounded_rect};
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Affine3A, Vec2, Vec3, vec2, vec3};
use sim::math::lerp;
use std::sync::LazyLock;

const WHEEL_RADIUS: f32 = 0.42;
const WHEEL_CENTRE: f32 = 0.75;
const DARK: Color = Color::srgb(0.15, 0.15, 0.16);
const FRAME: Color = Color::srgb(0.24, 0.24, 0.25);
const STEEL: Color = Color::srgb(0.44, 0.43, 0.42);
const RUBBER: Color = Color::srgb(0.10, 0.10, 0.11);
const GLASS: Color = Color::srgb(0.17, 0.21, 0.22);

/// Heights are above the rail top, lengths from the middle.
#[derive(Clone, Copy)]
pub struct RailcarShell<'a> {
    /// The roof from the eave to the middle, as (metres across, height).
    pub arch: &'a [Vec2],
    /// How far an end is set back, as (metres across, metres), from the middle to the side.
    pub plan: &'a [Vec2],
    /// How far an end reaches, as (height, metres), from the bottom up.
    pub nose: &'a [Vec2],
}

/// The value at a place on a line through points that go up or down in X.
fn on(line: &[Vec2], x: f32) -> f32 {
    for ends in line.windows(2) {
        let (from, to) = (ends[0], ends[1]);
        if (x - from.x) * (x - to.x) <= 0.0 && from.x != to.x {
            return lerp(from.y, to.y, (x - from.x) / (to.x - from.x));
        }
    }
    let (first, last) = (line[0], line[line.len() - 1]);
    if (x - first.x).abs() < (x - last.x).abs() { first.y } else { last.y }
}

fn sorted(mut values: Vec<f32>) -> Vec<f32> {
    values.sort_by(f32::total_cmp);
    values.dedup();
    values
}

/// Leaves out what the edges of a panel cut away.
fn add_piece(b: &mut ModelBuilder, corners: [Vec3; 4], outward: Vec3, color: Color) {
    if (corners[2] - corners[0]).cross(corners[3] - corners[1]).length() > 1e-5 {
        b.face(corners, outward, color);
    }
}

impl RailcarShell<'_> {
    pub fn half_width(&self) -> f32 {
        self.arch[0].x
    }

    pub fn eave(&self) -> f32 {
        self.arch[0].y
    }

    /// How far from the middle the end is at a place on it.
    pub fn reach_at(&self, across: f32, height: f32) -> f32 {
        on(self.nose, height) - on(self.plan, across.abs())
    }

    /// For something on an end, seen from outside: X to the right, Y the height.
    pub fn end_at(&self, end: f32, x: f32, height: f32) -> Affine3A {
        end_wall(end, self.reach_at(x, height))
    }

    /// Where an end bends between two heights, with these heights.
    fn bends(&self, bottom: f32, top: f32) -> Vec<f32> {
        let mut heights: Vec<_> = self.nose.iter().map(|n| n.x).filter(|h| *h > bottom && *h < top).collect();
        heights.extend([bottom, top]);
        sorted(heights)
    }

    /// A panel of an end that follows its shape, between its left and right edge at a height, in metres across.
    pub fn add_end_panel(
        &self,
        b: &mut ModelBuilder,
        end: f32,
        edges: impl Fn(f32) -> (f32, f32),
        (bottom, top): (f32, f32),
        proud: f32,
        color: Color,
    ) {
        let mut cuts: Vec<_> = self.plan.iter().flat_map(|p| [-p.x, p.x]).collect();
        cuts.extend([-self.half_width(), self.half_width()]);
        let cuts = sorted(cuts);
        let corner = |x: f32, height: f32| {
            let (from, to) = edges(height);
            let across = x.clamp(from, to);
            at(-end * across, height, end * (self.reach_at(across, height) + proud))
        };
        for heights in self.bends(bottom, top).windows(2) {
            for x in cuts.windows(2) {
                let low = [corner(x[0], heights[0]), corner(x[1], heights[0])];
                let high = [corner(x[1], heights[1]), corner(x[0], heights[1])];
                add_piece(b, [low[0], low[1], high[0], high[1]], at(0.0, 0.0, end), color);
            }
        }
    }

    /// The end under the arch of the roof.
    pub fn add_gable(&self, b: &mut ModelBuilder, end: f32, color: Color) {
        const LEVELS: i32 = 4;
        let cuts = sorted(self.plan.iter().chain(self.arch).map(|p| p.x).collect());
        for side in [-1.0, 1.0] {
            let corner = |across: f32, level: i32| {
                let height = lerp(self.eave(), on(self.arch, across), level as f32 / LEVELS as f32);
                at(side * across, height, end * self.reach_at(across, height))
            };
            for x in cuts.windows(2) {
                for level in 0..LEVELS {
                    let low = [corner(x[0], level), corner(x[1], level)];
                    let high = [corner(x[1], level + 1), corner(x[0], level + 1)];
                    add_piece(b, [low[0], low[1], high[0], high[1]], at(0.0, 0.2, end), color);
                }
            }
        }
    }

    /// The roof between two places, or up to the end if one of them is beyond it, coloured by the height.
    pub fn add_roof(
        &self,
        b: &mut ModelBuilder,
        rear: &RailcarShell,
        (from, to): (f32, f32),
        color_at: impl Fn(f32) -> Color,
    ) {
        for side in [-1.0, 1.0] {
            let corner = |p: Vec2, along: f32| {
                at(side * p.x, p.y, along.clamp(-rear.reach_at(p.x, p.y), self.reach_at(p.x, p.y)))
            };
            for ends in self.arch.windows(2) {
                let (low, high) = (ends[0], ends[1]);
                let corners = [corner(low, from), corner(low, to), corner(high, to), corner(high, from)];
                let outward = at(side * (low.x + high.x) / 2.0, 1.2, 0.0);
                b.face(corners, outward, color_at((low.y + high.y) / 2.0));
            }
        }
    }

    /// The side from a place on it to the corner of an end.
    pub fn add_corner(
        &self,
        b: &mut ModelBuilder,
        (side, end): (f32, f32),
        from: f32,
        (bottom, top): (f32, f32),
        color: Color,
    ) {
        let x = side * self.half_width();
        let corner = |height: f32| at(x, height, end * self.reach_at(self.half_width(), height));
        for heights in self.bends(bottom, top).windows(2) {
            let (low, high) = (heights[0], heights[1]);
            let corners = [at(x, low, end * from), corner(low), corner(high), at(x, high, end * from)];
            b.face(corners, at(side, 0.0, 0.0), color);
        }
    }

    /// The apron under an end and its sides that rise to the body behind it.
    pub fn add_apron(&self, b: &mut ModelBuilder, end: f32, apron: Apron) {
        let Apron { top, bottom, narrow, behind, color, edge } = apron;
        let across = |height: f32| lerp(narrow, self.half_width(), (height - bottom) / (top - bottom));
        let edges = |height: f32| (-across(height), across(height));
        let edge_top = bottom + edge.map_or(0.0, |(height, _)| height);
        self.add_end_panel(b, end, edges, (edge_top, top), 0.0, color);
        if let Some((_, edge_color)) = edge {
            self.add_end_panel(b, end, edges, (bottom, edge_top), 0.0, edge_color);
        }
        // Bends where the front does.
        let mut heights = self.bends(edge_top, top);
        heights.push(bottom);
        let heights = sorted(heights);
        for side in [-1.0, 1.0] {
            let corner = |height: f32| at(side * across(height), height, end * self.reach_at(across(height), height));
            for ends in heights.windows(2) {
                let (low, high) = (corner(ends[0]), corner(ends[1]));
                let body = at(side * self.half_width(), top, end * behind);
                b.face([low, high, body, low], at(side, -0.5, 0.0), color);
            }
        }
        // Dark behind it.
        let size = vec3(2.0 * self.half_width() - 0.3, 0.10, 0.7);
        b.block(at(0.0, top - 0.05, end * (behind + 0.25)), size, DARK);
    }
}

/// It gets narrower downwards.
pub struct Apron {
    pub top: f32,
    pub bottom: f32,
    /// Half its width at the bottom.
    pub narrow: f32,
    /// Where the body behind it begins.
    pub behind: f32,
    pub color: Color,
    /// How high its lower edge is, and its colour, if it has one of its own.
    pub edge: Option<(f32, Color)>,
}

pub struct Window {
    pub x: f32,
    pub bottom: f32,
    pub top: f32,
    pub width: f32,
    pub frame: Color,
    /// The height of its bar, if there is a hinged pane above it.
    pub bar: Option<f32>,
    pub radius: f32,
}

/// A window in a frame.
pub fn add_window(b: &mut ModelBuilder, wall: Affine3A, window: Window) {
    let Window { x, bottom, top, width, frame, bar, radius } = window;
    let mut pane = |(low, high): (f32, f32), wide: f32, round: f32, proud: f32, color: Color| {
        let outline = rounded_rect(round, vec2(x, (low + high) / 2.0), vec2(wide, high - low));
        b.slab_at(wall, &outline, 0.0, proud, color, false);
    };
    let Some(bar) = bar else {
        pane((bottom, top), width, radius, 0.010, frame);
        pane((bottom + 0.035, top - 0.035), width - 0.07, radius - 0.02, 0.016, GLASS);
        return;
    };
    pane((bottom, top), width, radius, 0.010, RUBBER);
    pane((bottom + 0.025, top - 0.025), width - 0.05, radius - 0.02, 0.014, GLASS);
    pane((bar, top - 0.01), width - 0.02, radius - 0.02, 0.022, frame);
    pane((bar + 0.045, top - 0.05), width - 0.10, 0.03, 0.028, GLASS);
}

pub static AXLE: LazyLock<Model> = LazyLock::new(|| ModelBuilder::make(build_axle));

/// One axle in its springs, with the brakes.
fn build_axle(b: &mut ModelBuilder) {
    for side in [-1.0, 1.0] {
        b.cylinder(
            at(side * (WHEEL_CENTRE - 0.07), WHEEL_RADIUS, 0.0),
            at(side * (WHEEL_CENTRE + 0.07), WHEEL_RADIUS, 0.0),
            WHEEL_RADIUS,
            24,
            STEEL,
        );
        b.cylinder(
            at(side * WHEEL_CENTRE, WHEEL_RADIUS, 0.0),
            at(side * (WHEEL_CENTRE + 0.075), WHEEL_RADIUS, 0.0),
            WHEEL_RADIUS - 0.07,
            24,
            DARK,
        );
        // The box hangs in a cradle between two springs.
        b.tipped_cylinder(
            at(side * 0.95, WHEEL_RADIUS, 0.0),
            at(side * 1.24, WHEEL_RADIUS, 0.0),
            0.13,
            12,
            FRAME,
            STEEL,
            false,
        );
        b.block(at(side * 1.10, 0.30, 0.0), vec3(0.22, 0.07, 0.98), FRAME);
        b.block(at(side * 1.10, 0.86, 0.0), vec3(0.24, 0.10, 1.30), FRAME);
        for end in [-1.0, 1.0] {
            for coil in 0..5 {
                b.cylinder(
                    at(side * 1.10, 0.36 + coil as f32 * 0.09, end * 0.33),
                    at(side * 1.10, 0.41 + coil as f32 * 0.09, end * 0.33),
                    0.12,
                    10,
                    STEEL,
                );
            }
            b.bar(at(side * 1.10, 0.30, end * 0.52), at(side * 1.10, 0.88, end * 0.62), 0.06, FRAME);
            // Brake shoe and its hanger.
            b.block(at(side * WHEEL_CENTRE, 0.45, end * 0.49), vec3(0.12, 0.30, 0.07), FRAME);
            b.bar(at(side * WHEEL_CENTRE, 0.50, end * 0.54), at(side * WHEEL_CENTRE, 0.90, end * 0.62), 0.06, FRAME);
            b.bar(at(side * WHEEL_CENTRE, 0.86, end * 0.72), at(side * WHEEL_CENTRE, 0.14, end * 0.56), 0.04, DARK);
        }
    }
    b.cylinder(at(-WHEEL_CENTRE, WHEEL_RADIUS, 0.0), at(WHEEL_CENTRE, WHEEL_RADIUS, 0.0), 0.08, 12, STEEL);
    b.cylinder(at(0.18, WHEEL_RADIUS, 0.0), at(0.48, WHEEL_RADIUS, 0.0), 0.22, 14, DARK);
}

/// Two rows of folds around the way to the next car of a unit.
pub fn add_bellows(b: &mut ModelBuilder, end: f32, from: f32, to: f32) {
    const FOLDS: i32 = 5;
    let depth = (to - from) / FOLDS as f32;
    for i in 0..FOLDS {
        let (width, height, color) =
            if i % 2 == 0 { (2.72, 2.36, RUBBER.lightened(0.07)) } else { (2.56, 2.24, RUBBER) };
        let along = from + (i as f32 + 0.5) * depth;
        b.block(at(0.0, 2.09, end * along), vec3(width, height, depth + 0.005), color);
    }
    b.block(at(0.0, 0.80, end * (from + to) / 2.0), vec3(0.35, 0.22, to - from + 0.6), DARK);
}
