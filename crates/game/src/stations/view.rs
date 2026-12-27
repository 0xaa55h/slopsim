//! Keeps the models of platforms, crosswalks, buildings and buffer stops up to date.

use super::buffer_stop;
use super::building_model;
use super::crosswalk_model::{self, CrosswalkLayout};
use super::platform_model::PlatformLook;
use crate::model::Part;
use crate::parallel;
use crate::railway::{Railway, Turn, Version};
use crate::scenery::Scenery;
use crate::tracks::place;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use glam::Affine3A;
use sim::stations::{Crosswalk, FarSides, StationBuilding};
use sim::tracks::{Sleepers, TrackCurve, TrackNetwork};
use std::collections::BTreeMap;

pub struct StationsPlugin;

impl Plugin for StationsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show);
    }
}

/// The models of things of one kind by their numbers, and what they were built from.
struct Shown<T>(BTreeMap<i32, (T, Entity)>);

impl<T> Default for Shown<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T: PartialEq + Sync> Shown<T> {
    fn clear(&mut self, scenery: &mut Scenery) {
        for (_, model) in std::mem::take(&mut self.0).into_values() {
            scenery.remove(model);
        }
    }

    /// Builds what is new or has changed, and removes what is gone.
    fn update(
        &mut self,
        wanted: impl Iterator<Item = (i32, T)>,
        scenery: &mut Scenery,
        name: &'static str,
        build: impl Fn(&T) -> Vec<Part> + Send + Sync,
    ) {
        let mut before = std::mem::take(&mut self.0);
        let mut new = Vec::new();
        for (id, wanted) in wanted {
            match before.remove(&id) {
                Some(same) if same.0 == wanted => _ = self.0.insert(id, same),
                other => {
                    if let Some((_, model)) = other {
                        scenery.remove(model);
                    }
                    new.push((id, wanted));
                }
            }
        }
        let built = parallel::map(&new, |(_, wanted)| build(wanted));
        for ((id, wanted), parts) in new.into_iter().zip(built) {
            self.0.insert(id, (wanted, scenery.add(name, parts)));
        }
        for (_, model) in before.into_values() {
            scenery.remove(model);
        }
    }
}

#[derive(Default)]
struct Models {
    version: Option<Version>,
    far_sides: FarSides,
    platforms: Shown<PlatformLook>,
    buildings: Shown<(StationBuilding, f32, String)>,
    crosswalks: Shown<(Crosswalk, CrosswalkLayout)>,
    /// All those of the modern and of the old kind together.
    stops: Shown<(bool, Vec<Affine3A>)>,
}

/// Frames after which the stations of a new game are built.
const AFTER: u32 = 2;

fn show(
    railway: Res<Railway>,
    mut scenery: Scenery,
    mut models: Local<Models>,
    mut turn: Local<Turn>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let version = Some(railway.network_version());
    if models.version == version {
        return;
    }
    let network = railway.network();
    let models = &mut *models;
    if !turn.has_come(railway.network_version(), AFTER) {
        // Those of the last game do not stay so long.
        models.platforms.clear(&mut scenery);
        models.buildings.clear(&mut scenery);
        models.crosswalks.clear(&mut scenery);
        models.stops.clear(&mut scenery);
        redraw.write(RequestRedraw);
        return;
    }
    models.version = version;

    let name_of = |station: i32| network.stations().get(&station).map(|s| s.name.clone()).unwrap_or_default();
    models.far_sides.update(network);
    let far_sides = &models.far_sides;
    // Track beside them may have come or gone, and their station may have another name.
    let platforms = network.platforms().values().map(|platform| {
        let look = PlatformLook {
            platform: platform.clone(),
            dips: platform.dips_at(network.crosswalks().values()),
            far: far_sides.of(platform.id).clone(),
            station: name_of(platform.station_id),
        };
        (platform.id, look)
    });
    models.platforms.update(platforms, &mut scenery, "Platform", PlatformLook::build);

    let buildings = network.buildings().values();
    let buildings = buildings.map(|b| (b.id, (*b, b.floor(network), name_of(b.station_id))));
    models.buildings.update(buildings, &mut scenery, "Building", |(building, floor, name)| {
        Part::all(building_model::build(building, *floor, name))
    });

    // Tracks and platforms on the way decide what it looks like.
    let crosswalks = network.crosswalks().values();
    let crosswalks = crosswalks.map(|c| (c.id, (*c, CrosswalkLayout::of(network, c))));
    models.crosswalks.update(crosswalks, &mut scenery, "Crosswalk", |(crosswalk, layout)| {
        Part::all(crosswalk_model::build(crosswalk, layout))
    });

    let stops = [false, true].map(|is_old| (i32::from(is_old), (is_old, stops(network, is_old))));
    models.stops.update(stops.into_iter(), &mut scenery, "BufferStops", |(is_old, places)| {
        vec![Part::shared(buffer_stop::model(*is_old), places.clone())]
    });
}

fn stops(network: &TrackNetwork, is_old: bool) -> Vec<Affine3A> {
    let ends = network.dead_ends().into_iter();
    let ends = ends.filter(|end| (end.segment.equipment.sleepers == Sleepers::Wood) == is_old);
    ends.map(|end| place(&TrackCurve::new(end.node.position, end.heading, 0.0, 0.0), 0.0, 0.0, 0.0)).collect()
}
