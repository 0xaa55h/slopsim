//! Puts models into the world that Bevy draws.

use crate::camera_rig::CameraRig;
use crate::detail::Detail;
use crate::model::{Look, Model, Part, Seen, Shape};
use crate::paint::{Paint, Paints};
use crate::repeated::{COPIES, Places, RepeatedMaterial, copies_mesh, divide, tag};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use glam::{Affine3A, Vec3A};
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

#[derive(Resource, Default)]
pub struct Library {
    /// Shared models that are in graphics memory already, by where they are in ordinary memory.
    models: HashMap<usize, Vec<Surface>>,
    /// Which places models in the world take up.
    taken: EntityHashMap<Vec<Range<usize>>>,
}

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
    /// Adds a model whose parts are placed in the world.
    pub fn add(&mut self, name: &'static str, parts: Vec<Part>) -> Entity {
        let model = self.commands.spawn((Name::new(name), Transform::default(), Visibility::default())).id();
        for Part { look, seen, has_shadow } in parts {
            let part =
                self.commands.spawn((Transform::default(), seen.visibility(self.rig.size()), ChildOf(model))).id();
            if seen != Seen::Always {
                self.commands.entity(part).insert(Detail(seen));
            }
            match look {
                Look::Own(paint, shape) => self.add_own(part, paint, shape, has_shadow),
                Look::Shared(shared, places) => self.add_shared(model, part, shared, &places),
            }
        }
        model
    }

    pub fn remove(&mut self, model: Entity) {
        for range in self.library.taken.remove(&model).unwrap_or_default() {
            self.places.remove(range);
        }
        self.commands.entity(model).despawn();
    }

    fn add_own(&mut self, part: Entity, paint: Paint, shape: Shape, has_shadow: bool) {
        let bounds = shape.bounds();
        let mesh = Mesh3d(self.meshes.add(shape.into_mesh()));
        let mut part = self.commands.entity(part);
        part.insert((mesh, MeshMaterial3d(self.paints.own(paint)), bounds, NoAutoAabb));
        if !has_shadow {
            part.insert(NotShadowCaster);
        }
    }

    fn add_shared(&mut self, model: Entity, part: Entity, shared: &'static Model, places: &[Affine3A]) {
        let range = self.places.add(places);
        for surface in self.surfaces(shared) {
            for (size, first) in divide(places.len()) {
                self.commands.spawn((
                    Mesh3d(surface.meshes[size].clone()),
                    MeshMaterial3d(surface.paint.clone()),
                    tag(range.start + first),
                    // The mesh knows nothing of where its copies are.
                    (bounds_at(&surface.bounds, &places[first..first + COPIES[size]]), NoAutoAabb),
                    ChildOf(part),
                ));
            }
        }
        self.library.taken.entry(model).or_default().push(range);
    }

    fn surfaces(&mut self, model: &'static Model) -> Vec<Surface> {
        let surfaces = self.library.models.entry(std::ptr::from_ref(model).addr()).or_insert_with(|| {
            let surface = |(paint, shape): &(Paint, Shape)| Surface {
                paint: self.paints.repeated(*paint),
                meshes: COPIES.map(|copies| self.meshes.add(copies_mesh(shape, copies))),
                bounds: shape.bounds(),
            };
            model.iter().map(surface).collect()
        });
        surfaces.clone()
    }
}

/// Around copies of something at different places.
fn bounds_at(bounds: &Aabb, places: &[Affine3A]) -> Aabb {
    let (mut least, mut most) = (Vec3A::INFINITY, Vec3A::NEG_INFINITY);
    for place in places {
        let centre = place.transform_point3a(bounds.center);
        let reach = place.matrix3.abs() * bounds.half_extents;
        (least, most) = (least.min(centre - reach), most.max(centre + reach));
    }
    Aabb::from_min_max(least.into(), most.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn bounds_reach_around_all_copies() {
        let bounds = Aabb::from_min_max(Vec3::new(-1.0, 0.0, -0.1), Vec3::new(1.0, 0.5, 0.1));
        let turned = Affine3A::from_rotation_translation(Quat::from_rotation_y(FRAC_PI_2), Vec3::new(10.0, 1.0, 0.0));
        let around = bounds_at(&bounds, &[Affine3A::IDENTITY, turned]);
        assert!(around.min().distance(Vec3A::new(-1.0, 0.0, -1.0)) < 1e-5, "{around:?}");
        assert!(around.max().distance(Vec3A::new(10.1, 1.5, 1.0)) < 1e-5, "{around:?}");
    }
}
