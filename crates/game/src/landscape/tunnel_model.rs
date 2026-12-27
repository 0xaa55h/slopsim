//! A tunnel the way they are built today: a concrete tube with a wide arch over both tracks, cut off
//! slantwise where it comes out of a round hill. Everything is measured from the foot of its
//! opening: X to the right, Z back into the hill.

use crate::model::{Model, Shape};
use crate::model_builder::{ModelBuilder, rounded_rect};
use crate::paint::Paint;
use crate::tones::Tones;
use bevy::color::Color;
use glam::{Affine3A, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use sim::map::Tunnel;
use sim::math::lerp;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::iter::successors;
use std::sync::{LazyLock, Mutex};

// The arch inside: where it begins to bend, and its height in the middle.
const SPRING: f32 = 3.4;
const HEIGHT: f32 = 9.5;
const LINING: f32 = 0.75;
/// Metres that the top of the opening lies behind its foot.
const SLANT: f32 = 6.0;
/// Metres to where it is too dark to see.
const DEPTH: f32 = 14.0;

const HILL_HEIGHT: f32 = 14.0;
/// It rises over these metres behind the opening, and falls to both sides from `HILL_TOP` metres
/// from the middle.
const HILL_RISE: f32 = 17.0;
const HILL_TOP: f32 = 2.0;
const HILL_ROWS: usize = 14;
const HILL_COLUMNS: usize = 9;
const ARCH_PIECES: usize = 24;

const CONCRETE: Color = Color::srgb(0.72, 0.72, 0.70);
const RIM: Color = Color::srgb(0.82, 0.82, 0.80);
const BLACK: Color = Color::srgb(0.015, 0.015, 0.02);
const LAMP: Color = Color::srgb(1.0, 0.95, 0.8);

/// Each is made once, for all tunnels of the same shape.
pub fn model(tunnel: &Tunnel) -> &'static Model {
    static MODELS: LazyLock<Mutex<HashMap<[u32; 3], &'static Model>>> = LazyLock::new(Mutex::default);
    let shape = [tunnel.half_width, tunnel.length, tunnel.slant].map(f32::to_bits);
    let mut models = MODELS.lock().expect("never poisoned");
    models.entry(shape).or_insert_with(|| {
        let mut model = build_tube(tunnel.half_width);
        model.push((Paint::Turf, build_hill(tunnel)));
        Box::leak(Box::new(model))
    })
}

/// The arch from its left foot over the top to its right foot, so many metres outside of the
/// lining's inner side.
fn arch(half_width: f32, beyond: f32) -> Vec<Vec2> {
    let (half, rise) = (half_width + beyond, HEIGHT + beyond - SPRING);
    let top = (0..=ARCH_PIECES).map(|i| {
        let (sin, cos) = (PI * i as f32 / ARCH_PIECES as f32).sin_cos();
        vec2(-cos * half, SPRING + sin * rise)
    });
    let foot = |x: f32| [vec2(x, 0.0), vec2(x, SPRING / 2.0)];
    let (left, [right_foot, right]) = (foot(-half), foot(half));
    left.into_iter().chain(top).chain([right, right_foot]).collect()
}

/// Metres behind the opening's foot to where the tube is cut off at a height.
fn cut_at(height: f32) -> f32 {
    SLANT * (height / (HEIGHT + LINING)).clamp(0.0, 1.0).powf(1.3)
}

fn hill_at(half_width: f32, x: f32, behind: f32) -> f32 {
    let bulge = |part: f32| {
        let part = part.clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part)
    };
    // It has to cover all of a tube that is wider than usual.
    let top = HILL_TOP + (half_width - Tunnel::HALF_WIDTH).max(0.0);
    let beside = bulge((x.abs() - top) / (half_width + Tunnel::HILL_BESIDE - top));
    HILL_HEIGHT * bulge(behind / HILL_RISE) * (1.0 - beside)
}

/// Darker the further inside it is, whatever the sun does.
fn shade(color: Color, part: f32) -> Color {
    color.toward(BLACK, 1.0 - (1.0 - part.clamp(0.0, 1.0)).powf(1.6))
}

fn build_tube(half_width: f32) -> Model {
    /// How far inside it gets darker, from its opening to where it is black.
    const ROWS: [f32; 6] = [0.0, 0.12, 0.27, 0.45, 0.7, 1.0];
    let rows = || ROWS.windows(2).map(|row| (row[0], row[1], f32::midpoint(row[0], row[1])));
    let mut b = ModelBuilder::new();
    let (inner, outer) = (arch(half_width, 0.0), arch(half_width, LINING));
    let cut = |point: Vec2| point.extend(cut_at(point.y));
    for (inside, outside) in inner.windows(2).zip(outer.windows(2)) {
        let (a, b_, c, d) = (inside[0], inside[1], outside[0], outside[1]);
        let outward = vec3(c.x + d.x, c.y + d.y - SPRING, 0.0);
        b.face([cut(a), cut(b_), cut(d), cut(c)], Vec3::NEG_Z, RIM);
        // The outside goes on below the hill.
        b.face([cut(c), cut(d), d.extend(HILL_RISE), c.extend(HILL_RISE)], outward, CONCRETE);
        for (from, to, middle) in rows() {
            let within = |point: Vec2, part: f32| point.extend(lerp(cut_at(point.y), DEPTH, part));
            let corners = [within(a, from), within(b_, from), within(b_, to), within(a, to)];
            b.glowing_face(corners, -outward, shade(CONCRETE.darkened(0.25), middle));
        }
    }
    // Joints of its concrete rings.
    for along in steps(2.5, 2.5, HILL_RISE) {
        for pair in outer.windows(2).filter(|pair| pair.iter().all(|point| cut_at(point.y) < along)) {
            b.bar(pair[0].extend(along), pair[1].extend(along), 0.05, CONCRETE.darkened(0.25));
        }
    }
    for (from, to, middle) in rows() {
        let (from, to) = (from * DEPTH, to * DEPTH);
        let floor = |left: f32, right: f32, up: f32| {
            [vec3(left, up, from), vec3(right, up, from), vec3(right, up, to), vec3(left, up, to)]
        };
        b.glowing_face(floor(-half_width, half_width, 0.04), Vec3::Y, shade(CONCRETE.darkened(0.45), middle));
        // A walkway along both walls.
        for side in [-1.0, 1.0] {
            let edge = side * (half_width - 0.9);
            let color = shade(CONCRETE, middle);
            b.glowing_face(floor(side * half_width, edge, 0.55), Vec3::Y, color);
            let step = [vec3(edge, 0.0, from), vec3(edge, 0.55, from), vec3(edge, 0.55, to), vec3(edge, 0.0, to)];
            b.glowing_face(step, Vec3::NEG_X * side, color.darkened(0.2));
        }
    }
    for along in steps(4.5, 3.0, DEPTH - 1.0) {
        for side in [-1.0, 1.0] {
            let x = side * (half_width - 0.06);
            let lamp = [(3.0, -0.4), (3.0, 0.4), (3.16, 0.4), (3.16, -0.4)].map(|(up, z)| vec3(x, up, along + z));
            b.glowing_face(lamp, Vec3::NEG_X * side, shade(LAMP, along / DEPTH * 0.35));
        }
    }
    for pair in inner.windows(2).filter(|pair| pair[1].x - pair[0].x > 1e-3) {
        let end = [pair[0].with_y(0.0), pair[1].with_y(0.0), pair[1], pair[0]].map(|point| point.extend(DEPTH));
        b.glowing_face(end, Vec3::NEG_Z, BLACK);
    }
    // A low kerb leads the ground up to the tube.
    for side in [-1.0, 1.0] {
        let place = Affine3A::from_translation(Vec3::X * side * (half_width + LINING + 0.35));
        b.slab_at(place, &rounded_rect(0.2, vec2(0.0, 0.3), vec2(0.7, 0.6)), 0.0, HILL_RISE / 2.0, CONCRETE, true);
    }
    b.build()
}

/// Metres from the first, so far apart, up to a limit.
fn steps(first: f32, apart: f32, limit: f32) -> impl Iterator<Item = f32> {
    successors(Some(first), move |along| Some(along + apart)).take_while(move |along| *along < limit)
}

/// In columns from the front to the map's edge. Those over the tube begin where the tube comes out
/// of the slope.
fn build_hill(tunnel: &Tunnel) -> Shape {
    let half_width = tunnel.half_width;
    let half = half_width + LINING;
    let column = |x: f32, behind: f32, height: f32| -> Vec<Vec3> {
        let row = |i: usize| {
            // Closer together where it is steep.
            let at = lerp(behind, tunnel.length + tunnel.slant * x, (i as f32 / HILL_ROWS as f32).powf(1.6));
            vec3(x, hill_at(half_width, x, at), at)
        };
        [vec3(x, height, behind)].into_iter().chain((1..=HILL_ROWS).map(row)).collect()
    };
    let beside = |side: f32, i: usize| {
        column(side * lerp(half, half_width + Tunnel::HILL_BESIDE, i as f32 / HILL_COLUMNS as f32), 0.0, 0.0)
    };
    let left = (1..=HILL_COLUMNS).rev().map(|i| beside(-1.0, i));
    let over = arch(half_width, LINING).into_iter().map(|point| column(point.x, slope_at(half_width, point), point.y));
    let right = (1..=HILL_COLUMNS).map(|i| beside(1.0, i));
    let columns: Vec<Vec<Vec3>> = left.chain(over).chain(right).collect();

    let mut hill = Shape::default();
    for point in columns.iter().flatten() {
        hill.vertices.push(*point);
        hill.uvs.push(point.xz());
    }
    hill.normals = vec![Vec3::ZERO; hill.vertices.len()];
    let number = |column: usize, row: usize| column * (HILL_ROWS + 1) + row;
    for column in 0..columns.len() - 1 {
        for row in 0..HILL_ROWS {
            let (near, far) = (number(column, row), number(column, row + 1));
            let (near_right, far_right) = (number(column + 1, row), number(column + 1, row + 1));
            for triangle in [[near, far_right, near_right], [near, far, far_right]] {
                let [a, b, c] = triangle.map(|i| hill.vertices[i]);
                let normal = (b - a).cross(c - a);
                // Columns over the sides of the tube meet at the back.
                if normal.length() > 1e-5 {
                    for corner in triangle {
                        hill.normals[corner] += normal.normalize();
                        hill.indices.push(corner as u32);
                    }
                }
            }
        }
    }
    hill.normals.iter_mut().for_each(|normal| *normal = normal.try_normalize().unwrap_or(Vec3::Y));
    // Where the map ends it is cut straight.
    for pair in columns.windows(2) {
        let (left, right) = (pair[0][HILL_ROWS], pair[1][HILL_ROWS]);
        let corners = [left.with_y(0.0), right.with_y(0.0), right, left];
        let first = hill.vertices.len() as u32;
        for corner in corners {
            hill.vertices.push(corner);
            hill.uvs.push(corner.xy());
            hill.normals.push(Vec3::Z);
        }
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            let [a, b, c] = triangle.map(|i: usize| corners[i]);
            if (b - a).cross(c - a).length() > 1e-5 {
                hill.indices.extend(triangle.map(|i| first + i as u32));
            }
        }
    }
    hill
}

/// Metres behind the opening to where the hill is as high as a point of the tube.
fn slope_at(half_width: f32, point: Vec2) -> f32 {
    let (mut low, mut high) = (0.0, HILL_RISE);
    for _ in 0..24 {
        let middle = f32::midpoint(low, high);
        if hill_at(half_width, point.x, middle) < point.y {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn hill_and_tube_are_whole() {
        for half_width in [3.3, Tunnel::HALF_WIDTH, 22.0] {
            for (paint, shape) in build_tube(half_width) {
                check_faces(&format!("{paint:?} of {half_width} m"), &shape);
            }
        }
        // Where columns begin above each other the hill is folded, but it is seen from both sides.
        for (half_width, length, slant) in [(Tunnel::HALF_WIDTH, Tunnel::HILL_LENGTH, 0.0), (22.0, 70.0, 1.35)] {
            let hill = build_hill(&Tunnel { portal: Vec2::ZERO, heading: 0.0, half_width, length, slant });
            assert_eq!(hill.uvs.len(), hill.vertices.len());
            assert!(hill.normals.iter().all(|normal| (normal.length() - 1.0).abs() < 1e-3 && normal.y >= 0.0));
            let bounds = hill.bounds();
            assert!((bounds.max().y - HILL_HEIGHT).abs() < 1e-3 && bounds.min().y.abs() < 1e-3);
        }
    }

    #[test]
    fn the_hill_begins_where_the_tube_comes_out_of_it() {
        for half_width in [3.3, Tunnel::HALF_WIDTH, 22.0] {
            for point in arch(half_width, LINING) {
                let behind = slope_at(half_width, point);
                assert!((hill_at(half_width, point.x, behind) - point.y).abs() < 0.01, "{point} of {half_width} m");
                assert!(behind <= HILL_RISE);
            }
        }
    }
}
