//! Shows the vehicles of all trains where they are, and marks locomotives that have no power.

use super::sway::{Sway, SwaySystems, feel};
use super::warning::{WarningPlugin, Warnings};
use super::{VehicleModel, model_of};
use crate::film::FilmSystems;
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use crate::tracks::{place, to_world};
use bevy::prelude::*;
use sim::tracks::{RAIL_TOP, TrackCurve};
use sim::trains::{Fleet, Stance, Train};
use std::collections::{BTreeMap, HashMap, HashSet};

pub struct VehiclesPlugin;

impl Plugin for VehiclesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Vehicles>().init_resource::<Sway>().add_plugins(WarningPlugin).add_systems(
            Update,
            (feel.in_set(SwaySystems).before(FilmSystems), show, rock.run_if(resource_changed::<Sway>)).chain(),
        );
    }
}

/// Metres up to the lower edge of the sign over a locomotive without power.
const WARNING_HEIGHT: f32 = 5.5;

/// Where its body, its front bogie and its rear bogie are.
pub fn stand(stance: &Stance) -> [Transform; 3] {
    let across = stance.front - stance.rear;
    let on_rail = |position, heading| {
        let place = place(&TrackCurve::new(position, heading, 0.0, 0.0), 0.0, 0.0, RAIL_TOP);
        Transform::from_matrix(place.into())
    };
    [
        on_rail(stance.middle(), across.to_angle()),
        on_rail(stance.front, stance.front_heading),
        on_rail(stance.rear, stance.rear_heading),
    ]
}

/// A vehicle in the world.
pub struct Shown {
    /// Its body, its front bogie and its rear bogie.
    parts: [Entity; 3],
    /// Its lowered and its raised pantograph.
    pantographs: Option<[Entity; 2]>,
    /// What is there while it is empty and while it is loaded.
    loads: Option<[Entity; 2]>,
    /// It has left the map, or has not come yet.
    is_beyond: bool,
}

impl Shown {
    pub fn add(model: &'static VehicleModel, places: [Transform; 3], scenery: &mut Scenery) -> Self {
        let [body, front, rear] = places;
        let body = scenery.add_movable("Vehicle", &model.body, body);
        let bogie: &'static crate::model::Model = model.bogie;
        let parts = [body, scenery.add_movable("Bogie", bogie, front), scenery.add_movable("Bogie", bogie, rear)];
        let pantographs = model.pantograph.as_ref().map(|p| [&p.lowered, &p.raised].map(|p| scenery.dress(body, p)));
        let loads = model.load.as_ref().map(|l| [&l.empty, &l.full].map(|look| scenery.dress(body, look)));
        let shown = Self { parts, pantographs, loads, is_beyond: false };
        shown.load(false, scenery);
        shown
    }

    pub fn remove(self, scenery: &mut Scenery) {
        self.parts.into_iter().for_each(|part| scenery.remove(part));
    }

    /// Hides it where there is no map.
    fn set_beyond(&mut self, is_beyond: bool, scenery: &mut Scenery) {
        if self.is_beyond != is_beyond {
            self.is_beyond = is_beyond;
            self.parts.into_iter().for_each(|part| scenery.show(part, !is_beyond));
        }
    }

    /// Lifts its pantograph or lowers it, if it has one.
    pub fn raise(&self, is_raised: bool, scenery: &mut Scenery) {
        choose(self.pantographs, is_raised, scenery);
    }

    /// Shows its load, if it can have one.
    pub fn load(&self, is_loaded: bool, scenery: &mut Scenery) {
        choose(self.loads, is_loaded, scenery);
    }
}

/// Shows the first of two looks of a thing or the second.
fn choose(looks: Option<[Entity; 2]>, is_second: bool, scenery: &mut Scenery) {
    for (look, is_seen) in looks.into_iter().flatten().zip([!is_second, is_second]) {
        scenery.show(look, is_seen);
    }
}

#[derive(Resource, Default)]
struct Vehicles {
    /// Of the trains and of the network.
    version: Option<(u64, Version)>,
    /// By the number of the vehicle, so that they stay when trains are joined or divided.
    shown: HashMap<i32, Shown>,
    /// Where the vehicles of each train were last.
    stances: BTreeMap<i32, Vec<Stance>>,
    /// The signs over locomotives without power, by the numbers of their trains.
    warnings: HashMap<i32, Vec<Entity>>,
}

fn show(
    railway: Res<Railway>,
    signs: Res<Warnings>,
    mut vehicles: ResMut<Vehicles>,
    mut scenery: Scenery,
    mut transforms: Query<&mut Transform>,
    mut commands: Commands,
) {
    if !railway.is_changed() {
        return;
    }
    let fleet = &railway.fleet;
    let Vehicles { version, shown, stances: shown_at, warnings } = &mut *vehicles;
    // Refitting track may put up or take down the wire.
    let now = (fleet.revision(), railway.network_version());
    if *version != Some(now) {
        // In another game the same numbers belong to other vehicles.
        let is_same_game = version.is_some_and(|(_, network)| network.0 == now.1.0);
        *version = Some(now);
        shown_at.clear();
        let cars = fleet.trains().values().flat_map(|train| train.cars());
        let present: HashSet<i32> = cars.map(|car| car.id).filter(|_| is_same_game).collect();
        for (_, gone) in shown.extract_if(|id, _| !present.contains(id)) {
            gone.remove(&mut scenery);
        }
        for sign in warnings.drain().flat_map(|(_, signs)| signs) {
            commands.entity(sign).despawn();
        }
    }
    for train in fleet.trains().values() {
        let stances = fleet.stances_of(train);
        if shown_at.get(&train.id()) == Some(&stances) {
            continue;
        }
        show_train(fleet, train, &stances, shown, &mut scenery, &mut transforms);
        for sign in warnings.remove(&train.id()).unwrap_or_default() {
            commands.entity(sign).despawn();
        }
        // One that moves is coasting through a neutral section.
        if train.is_powered() && train.speed() == 0.0 && !fleet.has_power(train) {
            let powered = train.vehicles().zip(&stances).filter(|(vehicle, _)| vehicle.is_powered());
            let seen = powered.filter(|(_, stance)| railway.map().has(stance.middle(), 0.0));
            let over = seen.map(|(_, stance)| to_world(stance.middle(), WARNING_HEIGHT));
            warnings.insert(train.id(), over.map(|place| commands.spawn(signs.sign(place)).id()).collect());
        }
        shown_at.insert(train.id(), stances);
    }
}

/// Leans the bodies of all vehicles, or puts them upright after a film.
fn rock(railway: Res<Railway>, sway: Res<Sway>, vehicles: Res<Vehicles>, mut transforms: Query<&mut Transform>) {
    for train in railway.fleet.trains().values() {
        let Some(stances) = vehicles.stances.get(&train.id()) else {
            continue;
        };
        for (car, stance) in train.cars().iter().zip(stances) {
            let [body, ..] = stand(&if car.is_turned { stance.turned() } else { *stance });
            if let Some(shown) = vehicles.shown.get(&car.id)
                && let Ok(mut transform) = transforms.get_mut(shown.parts[0])
            {
                transform.set_if_neq(body * sway.of(train, car));
            }
        }
    }
}

/// Puts the vehicles of a train where they are now.
fn show_train(
    fleet: &Fleet,
    train: &Train,
    stances: &[Stance],
    shown: &mut HashMap<i32, Shown>,
    scenery: &mut Scenery,
    transforms: &mut Query<&mut Transform>,
) {
    for (i, (car, stance)) in train.cars().iter().zip(stances).enumerate() {
        let places = stand(&if car.is_turned { stance.turned() } else { *stance });
        let vehicle = shown.entry(car.id).or_insert_with(|| Shown::add(model_of(car.vehicle), places, scenery));
        vehicle.set_beyond(!fleet.network().map().has(stance.middle(), 0.0), scenery);
        for (part, place) in vehicle.parts.into_iter().zip(places) {
            if let Ok(mut transform) = transforms.get_mut(part) {
                *transform = place;
            }
        }
        // They are only raised to a wire the vehicle can use.
        vehicle.raise(fleet.is_fed(train, i), scenery);
        vehicle.load(car.is_loaded, scenery);
    }
}
