//! What models consist of, as plain data. `scenery` turns it into what Bevy draws.

use crate::paint::Paint;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use glam::{Affine3A, Vec2, Vec3, Vec4};

/// Triangles with one paint. Front faces run anticlockwise. Attributes that the paint has no use
/// for stay empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    /// Linear, not sRGB.
    pub colors: Vec<Vec4>,
    pub indices: Vec<u32>,
    /// The texture's width runs along +X, for paints with a map of normals.
    pub has_tangents: bool,
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Joins corners that were added last into triangles around the first of them.
    pub(crate) fn fan(&mut self, first: u32, corners: u32) {
        for i in 1..corners.saturating_sub(1) {
            self.indices.extend([first, first + i, first + i + 1]);
        }
    }

    pub fn bounds(&self) -> Aabb {
        Aabb::enclosing(&self.vertices).unwrap_or_default()
    }

    pub fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        if self.has_tangents {
            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, 1.0]; self.vertices.len()]);
        }
        if !self.uvs.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        }
        if !self.colors.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

/// Shapes in different paints that belong together.
pub type Model = Vec<(Paint, Shape)>;

/// How far away something can be made out, in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Seen {
    #[default]
    Always,
    /// Too small to be seen from further away.
    Within(f32),
    /// Stands for things that are left out this far away.
    Beyond(f32),
}

/// Where a part's look comes from.
#[derive(Clone, Debug)]
pub enum Look {
    /// Built for this part only, already where it belongs.
    Own(Paint, Shape),
    /// Repeated at many places. Graphics memory holds it once for the whole game.
    Shared(&'static Model, Vec<Affine3A>),
}

/// A part of something in the world, shown or left out as one.
#[derive(Clone, Debug)]
pub struct Part {
    pub look: Look,
    pub seen: Seen,
    pub has_shadow: bool,
}

impl Part {
    pub fn own(paint: Paint, shape: Shape) -> Self {
        Self { look: Look::Own(paint, shape), seen: Seen::Always, has_shadow: true }
    }

    pub fn shared(model: &'static Model, places: Vec<Affine3A>) -> Self {
        Self { look: Look::Shared(model, places), seen: Seen::Always, has_shadow: true }
    }

    pub fn seen(self, seen: Seen) -> Self {
        Self { seen, ..self }
    }

    /// For things that are too low or too thin for a shadow that would be noticed.
    pub fn shadowless(self) -> Self {
        Self { has_shadow: false, ..self }
    }
}

/// Fails if a face would be invisible from the side its normals point to.
#[cfg(test)]
pub(crate) fn check_faces(name: &str, shape: &Shape) {
    assert_eq!(shape.vertices.len(), shape.normals.len(), "{name}: a normal for every vertex");
    assert!(shape.uvs.is_empty() || shape.uvs.len() == shape.vertices.len(), "{name}: texture coordinates");
    assert!(shape.colors.is_empty() || shape.colors.len() == shape.vertices.len(), "{name}: colours");
    assert!(!shape.is_empty(), "{name}: has faces");
    for (i, triangle) in shape.indices.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = [0, 1, 2].map(|k| shape.vertices[triangle[k] as usize]);
        let facing = (b - a).cross(c - a);
        assert!(facing.length() > 1e-9, "{name}: triangle {i} has no area: {a} {b} {c}");
        for corner in triangle {
            let normal = shape.normals[*corner as usize];
            assert!((normal.length() - 1.0).abs() < 1e-3, "{name}: normal {normal}");
            assert!(facing.dot(normal) > 0.0, "{name}: triangle {i} at {a} is wound the wrong way");
        }
    }
}
