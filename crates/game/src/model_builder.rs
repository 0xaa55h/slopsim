//! Collects flat-coloured shapes into one model, so a whole vehicle or signal takes few draw calls.
//! Points are (metres right, metres up, metres forward).

use crate::lettering::{Area, Picture, Piece, Style, atlas};
use crate::model::{Model, Shape};
use crate::paint::Paint;
use crate::tones::linear;
use bevy::color::Color;
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Default)]
pub struct ModelBuilder {
    painted: Shape,
    glowing: Shape,
    lettering: Shape,
    marking: Shape,
}

/// The view looks along -Z.
pub const fn at(right: f32, up: f32, forward: f32) -> Vec3 {
    Vec3::new(right, up, -forward)
}

/// A side of a vehicle as someone standing beside it sees it: X to their right, Y up and Z towards them.
pub fn side_wall(side: f32, half_width: f32) -> Affine3A {
    Affine3A::from_mat3_translation(
        Mat3::from_cols(at(0.0, 0.0, side), Vec3::Y, at(side, 0.0, 0.0)),
        at(side * half_width, 0.0, 0.0),
    )
}

/// The same for the front (1) or rear (-1) end.
pub fn end_wall(end: f32, half_length: f32) -> Affine3A {
    Affine3A::from_mat3_translation(
        Mat3::from_cols(at(-end, 0.0, 0.0), Vec3::Y, at(0.0, 0.0, end)),
        at(0.0, 0.0, end * half_length),
    )
}

/// Where something flat is put: X to the right of someone who reads it, and Z towards them.
/// Without a turn that is someone who looks along the view.
pub fn facing(place: Vec3, turn: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), place)
}

/// Moved in the directions of the place itself.
pub fn moved(place: Affine3A, right: f32, up: f32, out: f32) -> Affine3A {
    place * Affine3A::from_translation(Vec3::new(right, up, out))
}

/// The outline of a convex shape with its corners rounded, always with an even number of points.
pub fn rounded(radius: f32, corners: &[Vec2]) -> Vec<Vec2> {
    const PIECES: usize = 5;
    let count = corners.len();
    let mut outline = Vec::with_capacity(count * (PIECES + 1));
    for (i, &corner) in corners.iter().enumerate() {
        let back = (corners[(i + count - 1) % count] - corner).normalize_or_zero();
        let on = (corners[(i + 1) % count] - corner).normalize_or_zero();
        let half = back.angle_to(on).abs() / 2.0;
        let centre = corner + (back + on).normalize_or_zero() * radius / half.sin();
        let from = corner + back * radius / half.tan() - centre;
        let turn = from.angle_to(corner + on * radius / half.tan() - centre);
        outline.extend((0..=PIECES).map(|j| centre + Vec2::from_angle(turn * j as f32 / PIECES as f32).rotate(from)));
    }
    outline
}

/// A rounded upright rectangle around a point.
pub fn rounded_rect(radius: f32, centre: Vec2, size: Vec2) -> Vec<Vec2> {
    let half = size / 2.0;
    let across = Vec2::new(half.x, -half.y);
    rounded(radius, &[centre - half, centre + across, centre + half, centre - across])
}

impl ModelBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a model in one go.
    pub fn make(build: impl FnOnce(&mut Self)) -> Model {
        let mut builder = Self::new();
        build(&mut builder);
        builder.build()
    }

    /// A flat four-sided face, given in order around its edge, seen from the outward side.
    /// With two corners in one place it is a triangle.
    pub fn face(&mut self, corners: [Vec3; 4], outward: Vec3, color: Color) {
        add_face(&mut self.painted, corners, outward, color);
    }

    /// The same, but neither light nor shade changes it.
    pub fn glowing_face(&mut self, corners: [Vec3; 4], outward: Vec3, color: Color) {
        add_face(&mut self.glowing, corners, outward, color);
    }

    pub fn block(&mut self, centre: Vec3, size: Vec3, color: Color) {
        self.block_at(Affine3A::from_translation(centre), size, color);
    }

    pub fn block_at(&mut self, place: Affine3A, size: Vec3, color: Color) {
        let half = size / 2.0;
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let corner = |u: f32, v: f32| {
                    let mut corner = Vec3::ZERO;
                    corner[axis] = side * half[axis];
                    corner[(axis + 1) % 3] = u * half[(axis + 1) % 3];
                    corner[(axis + 2) % 3] = v * half[(axis + 2) % 3];
                    place.transform_point3(corner)
                };
                let mut outward = Vec3::ZERO;
                outward[axis] = side;
                let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                self.face(corners, place.transform_vector3(outward), color);
            }
        }
    }

    /// A square bar between two points.
    pub fn bar(&mut self, from: Vec3, to: Vec3, thickness: f32, color: Color) {
        let along = (to - from).normalize();
        let side = across(along);
        let basis = Mat3::from_cols(side, along.cross(side), along);
        let place = Affine3A::from_mat3_translation(basis, (from + to) / 2.0);
        self.block_at(place, Vec3::new(thickness, thickness, from.distance(to)), color);
    }

    pub fn cylinder(&mut self, from: Vec3, to: Vec3, radius: f32, sides: usize, color: Color) {
        self.tipped_cylinder(from, to, radius, sides, color, color, false);
    }

    /// Its far end has another colour, and may glow.
    #[expect(clippy::too_many_arguments, reason = "all of them are plain measures")]
    pub fn tipped_cylinder(
        &mut self,
        from: Vec3,
        to: Vec3,
        radius: f32,
        sides: usize,
        color: Color,
        tip: Color,
        tip_glows: bool,
    ) {
        let along = (to - from).normalize();
        let (u, v) = (across(along), along.cross(across(along)));
        let rim = |i: usize| {
            let (sin, cos) = (TAU * i as f32 / sides as f32).sin_cos();
            (u * cos + v * sin) * radius
        };
        for i in 0..sides {
            let (here, next) = (rim(i), rim(i + 1));
            self.face([from + here, from + next, to + next, to + here], here + next, color);
            if i % 2 != 0 {
                continue;
            }
            // Two rim pieces and the centre make one face of each end.
            let end = |centre: Vec3| [centre, centre + here, centre + next, centre + rim(i + 2)];
            self.face(end(from), -along, color);
            if tip_glows {
                self.glowing_face(end(to), along, tip);
            } else {
                self.face(end(to), along, tip);
            }
        }
    }

    /// An upright slab between two depths. The outline is (x, y) with an even number of points.
    pub fn slab(&mut self, outline: &[Vec2], back: f32, front: f32, color: Color) {
        self.slab_at(Affine3A::IDENTITY, outline, back, front, color, true);
    }

    /// Without a back it is left open, so that it can only be seen from the front.
    pub fn slab_at(&mut self, place: Affine3A, outline: &[Vec2], back: f32, front: f32, color: Color, has_back: bool) {
        let count = outline.len();
        let middle = outline.iter().sum::<Vec2>() / count as f32;
        let put = |point: Vec2, depth: f32| place.transform_point3(point.extend(depth));
        let point = |i: usize| outline[i % count];
        for i in 0..count {
            let (here, next) = (point(i), point(i + 1));
            let outward = place.transform_vector3((here + next - 2.0 * middle).extend(0.0));
            self.face([put(here, back), put(next, back), put(next, front), put(here, front)], outward, color);
            if i % 2 != 0 {
                continue;
            }
            for (depth, way) in [(back, Vec3::NEG_Z), (front, Vec3::Z)] {
                if has_back || depth == front {
                    let corners = [middle, here, next, point(i + 2)].map(|p| put(p, depth));
                    self.face(corners, place.transform_vector3(way), color);
                }
            }
        }
    }

    /// Writes a line in the middle of a place that `facing` or a wall gives. The height is that of
    /// the whole line; capital letters are about 0.7 of it. Neither light nor shade changes it.
    pub fn write(&mut self, place: Affine3A, text: &str, height: f32, color: Color, style: Style) {
        for piece in atlas().text(text, height, style) {
            add_piece(&mut self.lettering, place, piece, color);
        }
    }

    /// Writes a text as large as it fits, up to a height.
    pub fn write_within(&mut self, place: Affine3A, text: &str, width: f32, height: f32, color: Color, style: Style) {
        let corners = atlas().text(text, 1.0, style).into_iter().flat_map(|piece| piece.corners);
        let half = corners.map(|corner| corner.x.abs()).fold(0.01, f32::max);
        self.write(place, text, height.min(width / (2.0 * half)), color, style);
    }

    /// Puts up a picture. White parts of it get the colour.
    pub fn picture(&mut self, place: Affine3A, picture: Picture, width: f32, color: Color) {
        add_piece(&mut self.lettering, place, atlas().picture(picture, width), color);
    }

    /// The same, in the light of the paint around it.
    pub fn painted_picture(&mut self, place: Affine3A, picture: Picture, width: f32, color: Color) {
        add_piece(&mut self.marking, place, atlas().picture(picture, width), color);
    }

    pub fn build(self) -> Model {
        [
            (Paint::Painted, self.painted),
            (Paint::Glowing, self.glowing),
            (Paint::Lettering, self.lettering),
            (Paint::Marking, self.marking),
        ]
        .into_iter()
        .filter(|(_, shape)| !shape.is_empty())
        .collect()
    }
}

/// Level, at a right angle to a direction.
pub(crate) fn across(along: Vec3) -> Vec3 {
    along.cross(if along.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize()
}

fn add_face(shape: &mut Shape, [a, mut b, c, mut d]: [Vec3; 4], outward: Vec3, color: Color) {
    let mut normal = (c - a).cross(d - b).normalize_or_zero();
    if normal == Vec3::ZERO {
        // Where a band that gets narrower has come to its end.
        return;
    }
    if normal.dot(outward) < 0.0 {
        std::mem::swap(&mut b, &mut d);
        normal = -normal;
    }
    let first = shape.vertices.len() as u32;
    let mut count = 0;
    let is_at = |corner: Vec3, other: Vec3| corner.abs_diff_eq(other, 1e-5);
    for corner in [a, b, c, d] {
        if count > 0 && shape.vertices.last().is_some_and(|last| is_at(corner, *last)) || count > 1 && is_at(corner, a)
        {
            continue;
        }
        shape.vertices.push(corner);
        shape.normals.push(normal);
        shape.colors.push(linear(color));
        count += 1;
    }
    shape.fan(first, count);
}

fn add_piece(shape: &mut Shape, place: Affine3A, Piece { corners, area }: Piece, color: Color) {
    let first = shape.vertices.len() as u32;
    let normal = place.transform_vector3(Vec3::Z).normalize();
    let Area { from, to } = area;
    shape.vertices.extend(corners.map(|corner| place.transform_point3(corner.extend(0.0))));
    shape.uvs.extend([Vec2::new(from.x, to.y), to, Vec2::new(to.x, from.y), from]);
    shape.normals.extend([normal; 4]);
    shape.colors.extend([linear(color); 4]);
    shape.fan(first, 4);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn faces_look_outwards() {
        let model = ModelBuilder::make(|b| {
            b.block(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0), Color::WHITE);
            b.bar(Vec3::ZERO, Vec3::new(1.0, 1.0, 0.5), 0.1, Color::WHITE);
            b.bar(Vec3::ZERO, Vec3::Y, 0.1, Color::WHITE);
            b.cylinder(Vec3::ZERO, Vec3::new(0.0, 0.0, -2.0), 0.5, 12, Color::WHITE);
            b.slab(&rounded_rect(0.1, Vec2::ZERO, Vec2::ONE), -0.1, 0.1, Color::WHITE);
            for side in [-1.0, 1.0] {
                b.block_at(side_wall(side, 1.5), Vec3::ONE, Color::WHITE);
                b.block_at(end_wall(side, 1.5), Vec3::ONE, Color::WHITE);
            }
        });
        assert_eq!(model.len(), 1);
        check_faces("shapes", &model[0].1);
    }

    #[test]
    fn writing_is_read_from_the_front() {
        let place = facing(Vec3::new(5.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2);
        let model = ModelBuilder::make(|b| {
            b.write(place, "Jihlava", 0.5, Color::WHITE, Style::USUAL);
            b.painted_picture(place, Picture::DeutscheBahn, 1.0, Color::WHITE);
        });
        assert_eq!((model[0].0, model[1].0), (Paint::Lettering, Paint::Marking));
        for (_, shape) in &model {
            check_faces("writing", shape);
            assert!(shape.normals.iter().all(|normal| normal.distance(Vec3::X) < 1e-5));
        }
        // Its first letter is on the left of someone who looks along -X.
        assert!(model[0].1.vertices[0].z > 0.5);
    }

    #[test]
    fn a_block_encloses_its_middle() {
        let model = ModelBuilder::make(|b| b.block(Vec3::new(5.0, 1.0, 0.0), Vec3::new(2.0, 4.0, 6.0), Color::WHITE));
        let shape = &model[0].1;
        assert_eq!(shape.vertices.len(), 24);
        for (vertex, normal) in shape.vertices.iter().zip(&shape.normals) {
            assert!((*vertex - Vec3::new(5.0, 1.0, 0.0)).dot(*normal) > 0.9);
        }
        let bounds = shape.bounds();
        assert_eq!(
            (bounds.center, bounds.half_extents),
            (Vec3::new(5.0, 1.0, 0.0).into(), Vec3::new(1.0, 2.0, 3.0).into())
        );
    }

    #[test]
    fn two_corners_in_one_place_make_a_triangle() {
        let (a, b, c) = (Vec3::ZERO, Vec3::X, Vec3::Y);
        for corners in [[a, a, b, c], [a, b, b, c], [a, b, c, c], [a, b, c, a]] {
            let model = ModelBuilder::make(|m| m.glowing_face(corners, Vec3::NEG_Z, Color::WHITE));
            assert_eq!(model[0].0, Paint::Glowing);
            assert_eq!(model[0].1.indices.len(), 3);
            check_faces("triangle", &model[0].1);
        }
    }

    #[test]
    fn rounded_corners_stay_inside() {
        let outline = rounded_rect(0.2, Vec2::new(3.0, 1.0), Vec2::new(2.0, 1.0));
        assert_eq!(outline.len(), 24);
        for point in outline {
            let from_middle = (point - Vec2::new(3.0, 1.0)).abs();
            assert!(from_middle.x <= 1.0001 && from_middle.y <= 0.5001, "{point}");
            let corner = (from_middle - Vec2::new(0.8, 0.3)).max(Vec2::ZERO);
            assert!(corner.length() <= 0.2001, "{point} is outside a rounded corner");
        }
    }
}
