//! Lets a model be repeated at thousands of places. An entity for each of them would cost the
//! processor more time in every frame than everything else together, so an entity stands for a
//! handful, and the graphics card looks up their places in one buffer.

use crate::model::{Crowd, Place, Shape};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Mesh, MeshTag};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;
use std::collections::BTreeMap;
use std::ops::Range;

/// How many copies the meshes hold. Any number of places is made up from few of them.
pub const COPIES: [usize; 4] = [64, 16, 4, 1];

/// The rows of a matrix, and a colour.
type PackedPlace = [[f32; 4]; 4];

pub type RepeatedMaterial = ExtendedMaterial<StandardMaterial, Repeated>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct Repeated {
    #[storage(100, read_only)]
    places: Handle<ShaderBuffer>,
}

impl MaterialExtension for Repeated {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/repeated.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://game/repeated_shadow.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }
}

pub struct RepeatedPlugin;

impl Plugin for RepeatedPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "repeated.wesl");
        embedded_asset!(app, "repeated_shadow.wesl");
        app.add_plugins(MaterialPlugin::<RepeatedMaterial>::default())
            .init_resource::<Places>()
            .add_systems(PostUpdate, send_places);
    }
}

/// Where all repeated things stand.
#[derive(Resource)]
pub struct Places([Pool; Crowd::ALL.len()]);

/// The places of one crowd.
#[derive(Default)]
struct Pool {
    places: Vec<PackedPlace>,
    /// Lengths of the gaps that removed things left, by where they start.
    gaps: BTreeMap<usize, usize>,
    has_changed: bool,
    buffer: Handle<ShaderBuffer>,
}

impl FromWorld for Places {
    fn from_world(world: &mut World) -> Self {
        let mut buffers = world.resource_mut::<Assets<ShaderBuffer>>();
        Self(Crowd::ALL.map(|_| Pool { buffer: buffers.add(buffer(&[])), ..default() }))
    }
}

impl Places {
    pub fn material_part(&self, crowd: Crowd) -> Repeated {
        Repeated { places: self.0[crowd as usize].buffer.clone() }
    }

    /// Finds room for places that stay together. There may be more of it than places; nothing is
    /// seen in the rest.
    pub fn add(&mut self, crowd: Crowd, places: &[Place], room: usize) -> Range<usize> {
        self.0[crowd as usize].add(places, room)
    }

    /// Nothing may be drawn there any more.
    pub fn remove(&mut self, crowd: Crowd, range: Range<usize>) {
        self.0[crowd as usize].remove(range);
    }
}

impl Pool {
    fn add(&mut self, places: &[Place], room: usize) -> Range<usize> {
        self.has_changed = true;
        let gap = self.gaps.iter().find(|(_, length)| **length >= room).map(|(start, length)| (*start, *length));
        let start = if let Some((start, length)) = gap {
            self.gaps.remove(&start);
            if length > room {
                self.gaps.insert(start + room, length - room);
            }
            start
        } else {
            let start = self.places.len();
            self.places.resize(start + room, PackedPlace::default());
            start
        };
        let range = start..start + room;
        let taken = &mut self.places[range.clone()];
        taken.fill(PackedPlace::default());
        for (packed, place) in taken.iter_mut().zip(places) {
            *packed = pack(place);
        }
        range
    }

    fn remove(&mut self, mut range: Range<usize>) {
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

fn pack(place: &Place) -> PackedPlace {
    let rows = place.at.matrix3.transpose();
    let from = place.at.translation;
    [
        [rows.x_axis.x, rows.x_axis.y, rows.x_axis.z, from.x],
        [rows.y_axis.x, rows.y_axis.y, rows.y_axis.z, from.y],
        [rows.z_axis.x, rows.z_axis.y, rows.z_axis.z, from.z],
        place.tint.to_array(),
    ]
}

/// Graphics cards know no empty buffers.
fn buffer(places: &[PackedPlace]) -> ShaderBuffer {
    let places = if places.is_empty() { vec![PackedPlace::default()] } else { places.to_vec() };
    ShaderBuffer::new(places, RenderAssetUsages::RENDER_WORLD)
}

fn send_places(mut places: ResMut<Places>, mut buffers: ResMut<Assets<ShaderBuffer>>) {
    for pool in &mut places.bypass_change_detection().0 {
        if std::mem::take(&mut pool.has_changed)
            && let Some(mut sent) = buffers.get_mut(&pool.buffer)
        {
            *sent = buffer(&pool.places);
        }
    }
}

/// Tells the shader where in the buffer an entity's places start.
pub fn tag(first: usize) -> MeshTag {
    MeshTag::new(first as u32)
}

/// Divides so many things among meshes: which of `COPIES`, and the first thing it draws. At the
/// end there may be copies to spare, up to half of the last mesh, as every mesh costs more than those.
pub fn divide(count: usize) -> Vec<(usize, usize)> {
    let mut divided = Vec::new();
    let mut first = 0;
    for (size, copies) in COPIES.into_iter().enumerate() {
        while count > first && count - first >= copies.div_ceil(2) {
            divided.push((size, first));
            first += copies;
        }
    }
    divided
}

/// How many places so many things take up.
pub fn room_for(count: usize) -> usize {
    divide(count).last().map_or(0, |(size, first)| first + COPIES[*size])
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
    use glam::Affine3A;

    fn some(count: usize) -> Vec<Place> {
        (0..count).map(|i| Affine3A::from_translation(Vec3::new(i as f32, 2.0, 3.0)).into()).collect()
    }

    #[test]
    fn everything_is_drawn_once() {
        for count in [0, 1, 2, 3, 4, 31, 32, 63, 64, 65, 88, 200, 1000] {
            let mut drawn = 0;
            for (size, first) in divide(count) {
                assert_eq!(first, drawn);
                drawn += COPIES[size];
            }
            assert_eq!(drawn, room_for(count));
            assert!(drawn >= count && drawn <= count * 2, "{drawn} for {count}");
            assert!(divide(count).len() <= count / 64 + 5, "{count}: {:?}", divide(count));
        }
    }

    #[test]
    fn room_is_used_again() {
        let mut pool = Pool::default();
        let add = |pool: &mut Pool, count| pool.add(&some(count), count);
        let first = add(&mut pool, 10);
        let second = add(&mut pool, 5);
        let third = add(&mut pool, 7);
        assert_eq!((first.clone(), second.clone(), third.clone()), (0..10, 10..15, 15..22));
        pool.remove(first);
        assert_eq!(add(&mut pool, 4), 0..4);
        pool.remove(third);
        pool.remove(second);
        // What is left of the first joins the others.
        assert_eq!(pool.gaps, BTreeMap::from([(4, 18)]));
        // Nothing of what was there before shows up in the spare room.
        assert_eq!(pool.add(&some(2), 18), 4..22);
        assert!(pool.places[6..22].iter().all(|place| *place == PackedPlace::default()));
        assert!(pool.gaps.is_empty());
        assert_eq!(add(&mut pool, 1), 22..23);
    }

    #[test]
    fn rows_lead_into_the_world() {
        let place = Affine3A::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, 0.5),
            Quat::from_rotation_y(0.7),
            Vec3::new(4.0, 5.0, 6.0),
        );
        let point = Vec3::new(1.0, -2.0, 3.0);
        let packed = pack(&place.into());
        let there = Vec3::from_array([0, 1, 2].map(|i| Vec4::from_array(packed[i]).dot(point.extend(1.0))));
        assert!(there.distance(place.transform_point3(point)) < 1e-5);
    }
}
