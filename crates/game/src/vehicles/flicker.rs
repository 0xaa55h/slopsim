//! Finds faces of different colours that lie in one plane, one over the other, so that they flicker.

use crate::model::Model;
use crate::model_builder::across;
use glam::{IVec3, Vec2, Vec3, Vec4};
use std::collections::HashMap;

/// Square metres that are seen to flicker.
const NOTICED: f32 = 0.01;
/// Metres between planes that the graphics card cannot tell apart.
const SAME: f32 = 0.0008;

#[derive(Clone, Copy)]
struct Triangle {
    corners: [Vec3; 3],
    normal: Vec3,
    color: Vec4,
}

impl Triangle {
    fn is_near(&self, other: &Self) -> bool {
        let bounds = |t: &Self| {
            let [a, b, c] = t.corners;
            (a.min(b).min(c) - 0.001, a.max(b).max(c) + 0.001)
        };
        let ((from, to), (other_from, other_to)) = (bounds(self), bounds(other));
        from.cmplt(other_to).all() && other_from.cmplt(to).all()
    }

    /// Whether a line from one point to another goes through it.
    fn is_hit(&self, from: Vec3, to: Vec3) -> bool {
        let [a, b, c] = self.corners;
        let (way, ab, ac) = (to - from, b - a, c - a);
        let across = way.cross(ac);
        let slope = ab.dot(across);
        if slope.abs() < 1e-9 {
            return false;
        }
        let u = (from - a).dot(across) / slope;
        let turned = (from - a).cross(ab);
        let v = way.dot(turned) / slope;
        let along = ac.dot(turned) / slope;
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&along)
    }
}

/// Square metres and the place of each that nothing hides.
pub fn find(model: &Model) -> Vec<(f32, Vec3)> {
    let triangles = triangles_of(model);
    let mut facing: HashMap<IVec3, Vec<Triangle>> = HashMap::new();
    for triangle in &triangles {
        facing.entry((triangle.normal * 100.0).round().as_ivec3()).or_default().push(*triangle);
    }
    let mut found = Vec::new();
    for mut group in facing.into_values() {
        let normal = group[0].normal;
        // The camera is never below.
        if normal.y < -0.5 {
            continue;
        }
        let height = |t: &Triangle| t.corners[0].dot(normal);
        group.sort_by(|a, b| height(a).total_cmp(&height(b)));
        let right = across(normal);
        let up = normal.cross(right);
        for (i, first) in group.iter().enumerate() {
            for second in group[i + 1..].iter().take_while(|second| height(second) - height(first) < SAME) {
                if first.color.abs_diff_eq(second.color, 1e-4) || !first.is_near(second) {
                    continue;
                }
                let flat = |t: &Triangle| t.corners.map(|corner| Vec2::new(corner.dot(right), corner.dot(up)));
                let shared = shared_part(flat(first), flat(second));
                let area = area_of(&shared);
                if area.abs() <= NOTICED {
                    continue;
                }
                let middle = shared.iter().sum::<Vec2>() / shared.len() as f32;
                let place = right * middle.x + up * middle.y + normal * height(first);
                if !is_covered(&triangles, place, normal) {
                    found.push((area.abs(), place));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found
}

fn triangles_of(model: &Model) -> Vec<Triangle> {
    let shapes = model.iter().filter(|(paint, shape)| !paint.is_writing() && !shape.colors.is_empty());
    let triangles = shapes.flat_map(|(_, shape)| {
        shape.indices.as_chunks::<3>().0.iter().map(|corners| {
            let first = corners[0] as usize;
            Triangle {
                corners: corners.map(|corner| shape.vertices[corner as usize]),
                normal: shape.normals[first],
                color: shape.colors[first],
            }
        })
    });
    triangles.filter(|Triangle { corners: [a, b, c], .. }| (b - a).cross(c - a).length() > 0.002).collect()
}

/// Whether something is before a place, so that it is never seen: a panel on it, or the other wall from inside.
fn is_covered(triangles: &[Triangle], place: Vec3, normal: Vec3) -> bool {
    let (from, to) = (place + normal * 0.003, place + normal * 30.0);
    triangles.iter().any(|t| t.normal.dot(normal).abs() > 0.3 && t.is_hit(from, to))
}

/// Negative if the corners go round the other way.
fn area_of(corners: &[Vec2]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum::<f32>() / 2.0
}

/// The corners of what two triangles have in common.
fn shared_part(first: [Vec2; 3], second: [Vec2; 3]) -> Vec<Vec2> {
    let way = area_of(&second).signum();
    let mut left = first.to_vec();
    for i in 0..3 {
        let (from, to) = (second[i], second[(i + 1) % 3]);
        let inside = |point: Vec2| (to - from).perp_dot(point - from) * way;
        let mut cut = Vec::new();
        for (k, &point) in left.iter().enumerate() {
            let next = left[(k + 1) % left.len()];
            let (here, there) = (inside(point), inside(next));
            if here >= 0.0 {
                cut.push(point);
            }
            if (here >= 0.0) != (there >= 0.0) {
                cut.push(point.lerp(next, here / (here - there)));
            }
        }
        left = cut;
    }
    left
}

#[test]
fn it_finds_what_flickers() {
    use crate::model_builder::ModelBuilder;
    use bevy::color::Color;
    // The top of the smaller block looks out of the larger one, if at all.
    let blocks = |step: f32, color: Color| {
        let mut b = ModelBuilder::new();
        b.block(Vec3::Y, Vec3::ONE, Color::WHITE);
        b.block(Vec3::new(0.0, 1.0 + step, 0.0), Vec3::new(0.5, 1.0, 0.5), color);
        find(&b.build())
    };
    let flickers = blocks(0.0, Color::BLACK);
    let area: f32 = flickers.iter().map(|(area, _)| area).sum();
    assert!((area - 0.25).abs() < 0.001, "{flickers:?}");
    assert!(flickers.iter().all(|(_, place)| (place.y - 1.5).abs() < 0.001), "{flickers:?}");
    assert!(blocks(0.0, Color::WHITE).is_empty(), "nobody sees which of them is in front");
    assert!(blocks(0.01, Color::BLACK).is_empty(), "one is above the other");
    assert!(blocks(-0.01, Color::BLACK).is_empty(), "one is hidden");
}
