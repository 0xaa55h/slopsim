//! Puts models into the world that Bevy draws.

use crate::camera_rig::CameraRig;
use crate::detail::{Detail, Simpler};
use crate::model::{Crowd, Look, Model, Part, Place, Seen, Shape};
use crate::paint::{Paint, Paints};
use crate::repeated::{COPIES, Places, RepeatedMaterial, copies_mesh, divide, room_for, tag};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use glam::Vec3A;
use std::collections::HashMap;
use std::ops::Range;

/// One paint's share of a model that many things use.
#[derive(Clone)]
struct Surface {
    paint: Handle<RepeatedMaterial>,
    /// With as many copies as `repeated::COPIES` says.
    meshes: [Handle<Mesh>; COPIES.len()],
    bounds: Aabb,
}

/// Shared models that are in graphics memory already, by where they are in ordinary memory.
#[derive(Resource, Default)]
pub struct Library {
    repeated: HashMap<(usize, Crowd), Vec<Surface>>,
    single: HashMap<usize, Vec<(Handle<Mesh>, Paint, Aabb)>>,
    /// Which places models in the world take up.
    taken: EntityHashMap<Vec<(Crowd, Range<usize>)>>,
}

/// Metres up to which writing on a vehicle or a signal can be made out.
const WRITING_SEEN: f32 = 280.0;

#[derive(SystemParam)]
pub struct Scenery<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    paints: Res<'w, Paints>,
    library: ResMut<'w, Library>,
    places: ResMut<'w, Places>,
    rig: Single<'w, 's, &'static CameraRig>,
}

impl Scenery<'_, '_> {
    /// The ground in the middle of the view. What is near it is built first.
    pub fn focus(&self) -> Vec2 {
        self.rig.focus()
    }

    /// Adds a model whose parts are placed in the world.
    pub fn add(&mut self, name: &'static str, parts: Vec<Part>) -> Entity {
        let model = self.commands.spawn((Name::new(name), Transform::default(), Visibility::default())).id();
        for Part { look, seen, in_film, simple, has_shadow } in parts {
            let part =
                self.commands.spawn((Transform::default(), seen.visibility(self.rig.size()), ChildOf(model))).id();
            let bounds = match look {
                Look::Own(paint, shape) => self.add_own(part, paint, shape, has_shadow),
                Look::Shared(shared, places, crowd) => {
                    self.add_shared(model, part, shared, simple, &places, crowd, has_shadow)
                }
            };
            if seen != Seen::Always || in_film.is_some() {
                self.commands.entity(part).insert(Detail::new(seen, in_film, bounds));
            }
        }
        model
    }

    pub fn remove(&mut self, model: Entity) {
        for (crowd, range) in self.library.taken.remove(&model).unwrap_or_default() {
            self.places.remove(crowd, range);
        }
        self.commands.entity(model).despawn();
    }

    /// Adds a model that is used by many things, but with a place of its own in `Transform`.
    pub fn add_movable(&mut self, name: &'static str, model: &'static Model, place: Transform) -> Entity {
        let thing = self.commands.spawn((Name::new(name), place, Visibility::default())).id();
        self.dress(thing, model);
        thing
    }

    /// Adds another model to something, in the same place.
    pub fn dress(&mut self, thing: Entity, model: &'static Model) -> Entity {
        let dress = self.commands.spawn((Transform::default(), Visibility::default(), ChildOf(thing))).id();
        let surfaces = self.library.single.entry(std::ptr::from_ref(model).addr()).or_insert_with(|| {
            let surface =
                |(paint, shape): &(Paint, Shape)| (self.meshes.add(shape.clone().into_mesh()), *paint, shape.bounds());
            model.iter().map(surface).collect()
        });
        for (mesh, paint, bounds) in surfaces.clone() {
            let seen = if paint.is_writing() { Seen::Within(WRITING_SEEN) } else { Seen::Always };
            let look = (Transform::default(), seen.visibility(self.rig.size()), ChildOf(dress));
            let part = self.commands.spawn((look, Mesh3d(mesh), bounds, NoAutoAabb)).id();
            self.paint(part, paint);
            if seen != Seen::Always {
                self.commands.entity(part).insert(Detail::new(seen, None, bounds));
            }
        }
        dress
    }

    /// Shows something that `dress` gave, or leaves it out.
    pub fn show(&mut self, dress: Entity, is_seen: bool) {
        self.commands.entity(dress).insert(if is_seen { Visibility::Inherited } else { Visibility::Hidden });
    }

    /// Puts something added here elsewhere. Commands of another system parameter might come before those
    /// that add it.
    pub fn move_to(&mut self, thing: Entity, place: Transform) {
        self.commands.entity(thing).insert(place);
    }

    fn paint(&mut self, part: Entity, paint: Paint) {
        let mut part = self.commands.entity(part);
        if paint.is_halo() {
            part.insert((MeshMaterial3d(self.paints.halo(paint)), NotShadowCaster));
        } else {
            part.insert(MeshMaterial3d(self.paints.own(paint)));
        }
        if paint.is_writing() {
            part.insert(NotShadowCaster);
        }
    }

    fn add_own(&mut self, part: Entity, paint: Paint, shape: Shape, has_shadow: bool) -> Aabb {
        let bounds = shape.bounds();
        let mesh = Mesh3d(self.meshes.add(shape.into_mesh()));
        self.commands.entity(part).insert((mesh, bounds, NoAutoAabb));
        self.paint(part, paint);
        if !has_shadow {
            self.commands.entity(part).insert(NotShadowCaster);
        }
        bounds
    }

    fn add_shared(
        &mut self,
        thing: Entity,
        part: Entity,
        model: &'static Model,
        simple: Option<(&'static Model, f32)>,
        places: &[Place],
        crowd: Crowd,
        has_shadow: bool,
    ) -> Aabb {
        let mut around: Option<Aabb> = None;
        let range = self.places.add(crowd, places, room_for(places.len()));
        let simple_surfaces = simple.map_or_else(Vec::new, |(simple, _)| self.surfaces(simple, crowd));
        let mut meshes = Vec::new();
        for (i, surface) in self.surfaces(model, crowd).into_iter().enumerate() {
            for (size, first) in divide(places.len()) {
                let drawn = &places[first..(first + COPIES[size]).min(places.len())];
                // The mesh knows nothing of where its copies are.
                let bounds = bounds_at(&surface.bounds, drawn);
                around = Some(around.map_or(bounds, |around| join(&around, &bounds)));
                let mut copies = self.commands.spawn((
                    Mesh3d(surface.meshes[size].clone()),
                    MeshMaterial3d(surface.paint.clone()),
                    tag(range.start + first),
                    (bounds, NoAutoAabb),
                    ChildOf(part),
                ));
                if !has_shadow {
                    copies.insert(NotShadowCaster);
                }
                if let Some(simple) = simple_surfaces.get(i) {
                    meshes.push((copies.id(), [surface.meshes[size].clone(), simple.meshes[size].clone()]));
                }
            }
        }
        self.library.taken.entry(thing).or_default().push((crowd, range));
        let around = around.unwrap_or_default();
        if let Some((_, beyond)) = simple {
            self.commands.entity(part).insert(Simpler::new(beyond, around, meshes));
        }
        around
    }

    fn surfaces(&mut self, model: &'static Model, crowd: Crowd) -> Vec<Surface> {
        let surfaces = self.library.repeated.entry((std::ptr::from_ref(model).addr(), crowd)).or_insert_with(|| {
            let surface = |(paint, shape): &(Paint, Shape)| Surface {
                paint: self.paints.repeated(*paint, crowd),
                meshes: COPIES.map(|copies| self.meshes.add(copies_mesh(shape, copies))),
                bounds: shape.bounds(),
            };
            model.iter().map(surface).collect()
        });
        surfaces.clone()
    }
}

fn join(a: &Aabb, b: &Aabb) -> Aabb {
    Aabb::from_min_max(a.min().min(b.min()).into(), a.max().max(b.max()).into())
}

/// Around copies of something at different places.
fn bounds_at(bounds: &Aabb, places: &[Place]) -> Aabb {
    let (mut least, mut most) = (Vec3A::INFINITY, Vec3A::NEG_INFINITY);
    for Place { at: place, .. } in places {
        let centre = place.transform_point3a(bounds.center);
        let reach = place.matrix3.abs() * bounds.half_extents;
        (least, most) = (least.min(centre - reach), most.max(centre + reach));
    }
    Aabb::from_min_max(least.into(), most.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Affine3A;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn bounds_reach_around_all_copies() {
        let bounds = Aabb::from_min_max(Vec3::new(-1.0, 0.0, -0.1), Vec3::new(1.0, 0.5, 0.1));
        let turned = Affine3A::from_rotation_translation(Quat::from_rotation_y(FRAC_PI_2), Vec3::new(10.0, 1.0, 0.0));
        let around = bounds_at(&bounds, &[Affine3A::IDENTITY.into(), turned.into()]);
        assert!(around.min().distance(Vec3A::new(-1.0, 0.0, -1.0)) < 1e-5, "{around:?}");
        assert!(around.max().distance(Vec3A::new(10.1, 1.5, 1.0)) < 1e-5, "{around:?}");
    }
}
