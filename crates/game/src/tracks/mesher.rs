//! Builds shapes that follow a track curve.

use crate::model::Shape;
use glam::{Affine3A, Mat3, Vec2, Vec3};
use sim::math::{ceil_to_int, direction, right_of};
use sim::tracks::TrackCurve;
use std::f32::consts::PI;

/// Curves are made of straight pieces that lie at most so far beside them, but none is made shorter than this.
const MOST_ASIDE: f32 = 0.003;
const LEAST_STEP: f32 = 3.0;
/// Straight track needs no more pieces for its shape, but textures jitter on very long triangles.
const MAX_STRAIGHT_STEP: f32 = 20.0;

pub fn to_world(ground: Vec2, height: f32) -> Vec3 {
    Vec3::new(ground.x, height, ground.y)
}

/// Local X points right of the track, local -Z along it.
pub fn place(curve: &TrackCurve, along: f32, right: f32, height: f32) -> Affine3A {
    let heading = curve.heading_at(along);
    let side = right_of(heading);
    let basis = Mat3::from_cols(to_world(side, 0.0), Vec3::Y, -to_world(direction(heading), 0.0));
    Affine3A::from_mat3_translation(basis, to_world(curve.point_at(along) + side * right, height))
}

/// The same place, looking the other way.
pub fn turned(place: Affine3A) -> Affine3A {
    place * Affine3A::from_rotation_y(PI)
}

/// What the ends of a swept shape look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ends {
    Open,
    /// Upright faces. Outlines have to be symmetrical.
    Closed,
    /// They run out to the ground over so many metres. Outlines have to be symmetrical.
    Sloping(f32),
}

/// Sweeps cross-section outlines along curves. Outline points are (metres right, height),
/// listed left to right over the top. Texture coordinates are metres.
pub fn sweep<'a>(curves: impl IntoIterator<Item = &'a TrackCurve>, ends: Ends, outlines: &[&[Vec2]]) -> Shape {
    let mut shape = Shape { has_tangents: true, ..Shape::default() };
    for curve in curves {
        let longest = longest_step(curve);
        let steps = ceil_to_int(curve.length / longest).max(1) as u32;
        let frames: Vec<Affine3A> =
            (0..=steps).map(|i| place(curve, curve.length * i as f32 / steps as f32, 0.0, 0.0)).collect();
        for outline in outlines {
            for edge in outline.windows(2) {
                add_strip(&mut shape, &frames, edge[0], edge[1]);
            }
            let (start, end) = (turned(frames[0]), frames[steps as usize]);
            for frame in [end, start] {
                match ends {
                    Ends::Open => {}
                    Ends::Closed => close(&mut shape, outline, frame),
                    Ends::Sloping(metres) => slope_out(&mut shape, outline, frame, metres),
                }
            }
        }
    }
    shape
}

/// How long the pieces of a curve may be.
fn longest_step(curve: &TrackCurve) -> f32 {
    if curve.is_straight() {
        return MAX_STRAIGHT_STEP;
    }
    (8.0 * MOST_ASIDE / curve.curvature.abs()).sqrt().clamp(LEAST_STEP, MAX_STRAIGHT_STEP)
}

/// One edge of an outline along the whole curve.
fn add_strip(shape: &mut Shape, frames: &[Affine3A], left: Vec2, right: Vec2) {
    let across = (right - left).normalize();
    let first = shape.vertices.len() as u32;
    for frame in frames {
        let normal = frame.transform_vector3(Vec3::new(-across.y, across.x, 0.0));
        for corner in [left, right] {
            let vertex = frame.transform_point3(corner.extend(0.0));
            shape.vertices.push(vertex);
            shape.normals.push(normal);
            // World-aligned, so overlapping beds at switches look like one.
            shape.uvs.push(Vec2::new(vertex.x, vertex.z));
        }
    }
    for i in 0..frames.len() as u32 - 1 {
        let at = first + i * 2;
        shape.indices.extend([at, at + 3, at + 2, at, at + 1, at + 3]);
    }
}

/// Upright bands between the left and the right half.
fn close(shape: &mut Shape, outline: &[Vec2], frame: Affine3A) {
    let on = |i: usize| frame.transform_point3(outline[i].extend(0.0));
    let last = outline.len() - 1;
    for i in 0..outline.len() / 2 - 1 {
        fan(shape, &[on(i + 1), on(last - i - 1), on(last - i), on(i)]);
    }
}

/// The outline's top reaches out to the ground while its foot stays.
fn slope_out(shape: &mut Shape, outline: &[Vec2], frame: Affine3A, metres: f32) {
    let foot = outline[0].y;
    let out = |point: Vec2| frame.transform_point3(Vec3::new(point.x, foot, -metres));
    let on = |point: Vec2| frame.transform_point3(point.extend(0.0));
    for edge in outline.windows(2) {
        let (left, right) = (edge[0], edge[1]);
        match (left.y > foot, right.y > foot) {
            (true, true) => fan(shape, &[on(left), on(right), out(right), out(left)]),
            (true, false) => fan(shape, &[on(left), on(right), out(left)]),
            _ => fan(shape, &[on(left), on(right), out(right)]),
        }
    }
}

/// Corners run anticlockwise, seen from outside.
fn fan(shape: &mut Shape, corners: &[Vec3]) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
    let first = shape.vertices.len() as u32;
    for corner in corners {
        shape.vertices.push(*corner);
        shape.normals.push(normal);
        // Upright faces would only show one line of a texture seen from above.
        let is_upright = normal.y <= 0.1;
        shape.uvs.push(if is_upright {
            Vec2::new(corner.x + corner.z, corner.y)
        } else {
            Vec2::new(corner.x, corner.z)
        });
    }
    shape.fan(first, corners.len() as u32);
}

/// The outline of an upright rectangle, open below.
pub const fn upright(centre: f32, width: f32, bottom: f32, top: f32) -> [Vec2; 4] {
    let (left, right) = (centre - width / 2.0, centre + width / 2.0);
    [Vec2::new(left, bottom), Vec2::new(left, top), Vec2::new(right, top), Vec2::new(right, bottom)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn long_track_is_made_of_short_pieces() {
        // Textures jitter on triangles that are hundreds of metres long.
        let curve = TrackCurve::new(Vec2::new(-450.0, 3.0), 0.0, 900.0, 0.0);
        let shape = sweep([&curve], Ends::Open, &[&upright(0.0, 3.0, 0.0, 0.3)]);
        let longest = shape
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let x = [0, 1, 2].map(|i| shape.vertices[t[i] as usize].x);
                x.iter().fold(f32::MIN, |a, b| a.max(*b)) - x.iter().fold(f32::MAX, |a, b| a.min(*b))
            })
            .fold(0.0, f32::max);
        assert!(longest <= 21.0, "a piece is {longest} m long");
    }

    #[test]
    fn wide_curves_are_made_of_longer_pieces() {
        let step = |radius: f32| longest_step(&TrackCurve::new(Vec2::ZERO, 0.0, 100.0, 1.0 / radius));
        assert_eq!(step(190.0), LEAST_STEP);
        for radius in [500.0, -1500.0, 5000.0] {
            let aside = step(radius).powi(2) / radius.abs() / 8.0;
            assert!(step(radius) > LEAST_STEP && aside < MOST_ASIDE + 1e-5, "{aside} at {radius}");
        }
    }

    #[test]
    fn faces_look_outwards() {
        let bed = [Vec2::new(-2.3, 0.0), Vec2::new(-1.6, 0.3), Vec2::new(1.6, 0.3), Vec2::new(2.3, 0.0)];
        for curvature in [0.0, 0.004, -0.004] {
            let curve = TrackCurve::new(Vec2::new(10.0, -20.0), 0.7, 40.0, curvature);
            for ends in [Ends::Open, Ends::Closed, Ends::Sloping(0.7)] {
                check_faces(&format!("{ends:?} {curvature}"), &sweep([&curve], ends, &[&bed]));
            }
        }
    }

    #[test]
    fn ends_reach_out_only_if_they_slope() {
        let bed = [Vec2::new(-2.3, 0.0), Vec2::new(-1.6, 0.3), Vec2::new(1.6, 0.3), Vec2::new(2.3, 0.0)];
        let curve = TrackCurve::new(Vec2::ZERO, 0.0, 40.0, 0.0);
        for (ends, over) in [(Ends::Closed, 0.0), (Ends::Sloping(0.7), 0.7)] {
            let shape = sweep([&curve], ends, &[&bed]);
            let bounds = shape.bounds();
            assert!((bounds.min().x + over).abs() < 1e-4 && (bounds.max().x - 40.0 - over).abs() < 1e-4, "{bounds:?}");
            for (normal, vertex) in shape.normals.iter().zip(&shape.vertices) {
                // Sides look sideways, and ends away from the track.
                assert!(
                    normal.x.abs() < 1e-4 || (normal.x > 0.0) == (vertex.x > 20.0),
                    "{ends:?}: {normal} at {vertex}"
                );
            }
            assert!(shape.normals.iter().any(|n| n.x > 0.1) && shape.normals.iter().any(|n| n.x < -0.1));
        }
    }

    #[test]
    fn places_look_along_the_track() {
        let curve = TrackCurve::new(Vec2::new(5.0, 6.0), 0.0, 40.0, 0.0);
        let there = place(&curve, 10.0, 2.0, 1.0);
        assert!(there.transform_point3(Vec3::ZERO).distance(Vec3::new(15.0, 1.0, 8.0)) < 1e-4);
        assert!(there.transform_vector3(Vec3::NEG_Z).distance(Vec3::X) < 1e-6);
        assert!(turned(there).transform_vector3(Vec3::NEG_Z).distance(Vec3::NEG_X) < 1e-6);
    }
}
