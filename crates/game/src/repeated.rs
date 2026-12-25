//! Lets a model be repeated at thousands of places. An entity for each of them would cost the
//! processor more time in every frame than everything else together, so an entity stands for a
//! handful, and the graphics card looks up their places in one buffer.

use crate::model::Shape;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Mesh, MeshTag};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use glam::Affine3A;
use std::collections::BTreeMap;
use std::ops::Range;

/// How many copies the meshes hold. Any number of places is made up from few of them.
pub const COPIES: [usize; 4] = [64, 16, 4, 1];

/// The rows of a matrix.
type PackedPlace = [[f32; 4]; 3];

pub type RepeatedMaterial = ExtendedMaterial<StandardMaterial, Repeated>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct Repeated {
    #[storage(100, read_only)]
    places: Handle<ShaderBuffer>,
}

// Their shadows would need a shader of their own; from above, nothing has any.
impl MaterialExtension for Repeated {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/repeated.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct RepeatedPlugin;

impl Plugin for RepeatedPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "repeated.wesl");
        app.add_plugins(MaterialPlugin::<RepeatedMaterial>::default())
            .init_resource::<Places>()
            .add_systems(PostUpdate, send_places);
    }
}

/// Where all repeated things stand.
#[derive(Resource)]
pub struct Places {
    places: Vec<PackedPlace>,
    /// Lengths of the gaps that removed things left, by where they start.
    gaps: BTreeMap<usize, usize>,
    has_changed: bool,
    buffer: Handle<ShaderBuffer>,
}

impl FromWorld for Places {
    fn from_world(world: &mut World) -> Self {
        let buffer = world.resource_mut::<Assets<ShaderBuffer>>().add(buffer(&[]));
        Self { places: Vec::new(), gaps: BTreeMap::new(), has_changed: false, buffer }
    }
}

impl Places {
    pub fn material_part(&self) -> Repeated {
        Repeated { places: self.buffer.clone() }
    }

    /// Finds room for places that stay together.
    pub fn add(&mut self, places: &[Affine3A]) -> Range<usize> {
        self.has_changed = true;
        let gap =
            self.gaps.iter().find(|(_, length)| **length >= places.len()).map(|(start, length)| (*start, *length));
        let start = if let Some((start, length)) = gap {
            self.gaps.remove(&start);
            if length > places.len() {
                self.gaps.insert(start + places.len(), length - places.len());
            }
            start
        } else {
            let start = self.places.len();
            self.places.resize(start + places.len(), PackedPlace::default());
            start
        };
        let range = start..start + places.len();
        for (packed, place) in self.places[range.clone()].iter_mut().zip(places) {
            *packed = pack(*place);
        }
        range
    }

    /// Nothing may be drawn there any more.
    pub fn remove(&mut self, mut range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        if let Some((&start, &length)) = self.gaps.range(..range.start).next_back()
            && start + length == range.start
        {
            self.gaps.remove(&start);
            range.start = start;
        }
        if let Some(length) = self.gaps.remove(&range.end) {
            range.end += length;
        }
        self.gaps.insert(range.start, range.len());
    }
}

fn pack(place: Affine3A) -> PackedPlace {
    let rows = place.matrix3.transpose();
    let from = place.translation;
    [
        [rows.x_axis.x, rows.x_axis.y, rows.x_axis.z, from.x],
        [rows.y_axis.x, rows.y_axis.y, rows.y_axis.z, from.y],
        [rows.z_axis.x, rows.z_axis.y, rows.z_axis.z, from.z],
    ]
}

/// Graphics cards know no empty buffers.
fn buffer(places: &[PackedPlace]) -> ShaderBuffer {
    let places = if places.is_empty() { vec![PackedPlace::default()] } else { places.to_vec() };
    ShaderBuffer::new(places, RenderAssetUsages::RENDER_WORLD)
}

fn send_places(mut places: ResMut<Places>, mut buffers: ResMut<Assets<ShaderBuffer>>) {
    if !std::mem::take(&mut places.bypass_change_detection().has_changed) {
        return;
    }
    if let Some(mut sent) = buffers.get_mut(&places.buffer) {
        *sent = buffer(&places.places);
    }
}

/// Tells the shader where in the buffer an entity's places start.
pub fn tag(first: usize) -> MeshTag {
    MeshTag::new(first as u32)
}

/// Divides so many things among meshes: which of `COPIES`, and the first thing it draws.
pub fn divide(count: usize) -> Vec<(usize, usize)> {
    let mut divided = Vec::new();
    let mut first = 0;
    for (size, copies) in COPIES.into_iter().enumerate() {
        while count - first >= copies {
            divided.push((size, first));
            first += copies;
        }
    }
    divided
}

/// A mesh that holds a shape so many times over.
pub fn copies_mesh(shape: &Shape, copies: usize) -> Mesh {
    let count = shape.vertices.len() as u32;
    // Bevy's shaders cannot do with only the second kind of texture coordinates.
    let uvs = if shape.uvs.is_empty() { &vec![Vec2::ZERO; count as usize] } else { &shape.uvs };
    let repeated = Shape {
        vertices: shape.vertices.repeat(copies),
        normals: shape.normals.repeat(copies),
        uvs: uvs.repeat(copies),
        colors: shape.colors.repeat(copies),
        indices: (0..copies as u32).flat_map(|copy| shape.indices.iter().map(move |i| i + copy * count)).collect(),
        has_tangents: false,
    };
    let numbers: Vec<_> =
        (0..copies).flat_map(|copy| std::iter::repeat_n([copy as f32, 0.0], count as usize)).collect();
    repeated.into_mesh().with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Places {
        Places { places: Vec::new(), gaps: BTreeMap::new(), has_changed: false, buffer: Handle::default() }
    }

    fn some(count: usize) -> Vec<Affine3A> {
        (0..count).map(|i| Affine3A::from_translation(Vec3::new(i as f32, 2.0, 3.0))).collect()
    }

    #[test]
    fn everything_is_drawn_once() {
        for count in [0, 1, 3, 4, 63, 64, 65, 200, 1000] {
            let mut drawn = 0;
            for (size, first) in divide(count) {
                assert_eq!(first, drawn);
                drawn += COPIES[size];
            }
            assert_eq!(drawn, count);
            assert!(divide(count).len() <= count / 64 + 9);
        }
    }

    #[test]
    fn room_is_used_again() {
        let mut places = places();
        let first = places.add(&some(10));
        let second = places.add(&some(5));
        let third = places.add(&some(7));
        assert_eq!((first.clone(), second.clone(), third.clone()), (0..10, 10..15, 15..22));
        places.remove(first);
        assert_eq!(places.add(&some(4)), 0..4);
        places.remove(third);
        places.remove(second);
        // What is left of the first joins the others.
        assert_eq!(places.gaps, BTreeMap::from([(4, 18)]));
        assert_eq!(places.add(&some(18)), 4..22);
        assert!(places.gaps.is_empty());
        assert_eq!(places.add(&some(1)), 22..23);
    }

    #[test]
    fn rows_lead_into_the_world() {
        let place = Affine3A::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, 0.5),
            Quat::from_rotation_y(0.7),
            Vec3::new(4.0, 5.0, 6.0),
        );
        let point = Vec3::new(1.0, -2.0, 3.0);
        let there = Vec3::from_array(pack(place).map(|row| Vec4::from_array(row).dot(point.extend(1.0))));
        assert!(there.distance(place.transform_point3(point)) < 1e-5);
    }
}
