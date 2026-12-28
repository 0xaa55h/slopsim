//! Locomotives, railcars and wagons.
#![allow(clippy::approx_constant, reason = "some places happen to be 3.14 m or 6.28 m away")]

mod cab_shell;
mod cabs;
mod class_210;
mod class_362;
mod class_742;
mod class_742_rebuilt;
mod class_754;
mod class_810;
mod coach;
mod comfort_jet;
mod container_wagon;
mod covered_wagon;
mod electric_parts;
mod flat_wagon;
#[cfg(test)]
mod flicker;
mod freight_parts;
mod open_wagon;
mod railcar_shell;
mod regionova;
mod shunter_parts;
mod sway;
mod tank_wagon;
mod traxx;
mod vectron;
mod view;
mod warning;

pub use cabs::{Cab, cab_of};
pub use sway::{Sway, SwaySystems};
pub use view::{Shown, VehiclesPlugin, stand};

use crate::lettering::{Picture, Style};
use crate::model::Model;
use crate::model_builder::{ModelBuilder, moved};
use bevy::color::Color;
use glam::Affine3A;
use sim::math::lerp;
use sim::random::SeededRandom;
use sim::trains::{Vehicle, every_vehicle};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::iter;
use std::sync::{LazyLock, OnceLock};

/// A vehicle whose body rides on two bogies, or on two axles.
pub struct VehicleModel {
    /// Placed between its bogies, with everything on it that never moves.
    pub body: Model,
    /// Placed on the track twice.
    pub bogie: &'static LazyLock<Model>,
    pub pantograph: Option<Pantograph>,
    pub load: Option<LoadModel>,
}

/// What is different about a wagon with a load and without it, in the place of the body.
pub struct LoadModel {
    /// Stanchions that lie down, for example. There may be nothing.
    pub empty: Model,
    pub full: Model,
}

/// The one that touches the wire, wherever there is one that the locomotive can use.
pub struct Pantograph {
    pub lowered: Model,
    pub raised: Model,
}

/// What a vehicle looks like. It is built when it is needed for the first time.
pub fn model_of(vehicle: Vehicle) -> &'static VehicleModel {
    static MODELS: LazyLock<HashMap<&'static str, OnceLock<VehicleModel>>> =
        LazyLock::new(|| every_vehicle().map(|vehicle| (vehicle.icon, OnceLock::new())).collect());
    MODELS[vehicle.icon].get_or_init(|| build(vehicle.icon))
}

fn build(icon: &str) -> VehicleModel {
    match icon {
        "362_original" => class_362::build(class_362::Livery::Original),
        "362_cd" => class_362::build(class_362::Livery::CeskeDrahy),
        "362_regiojet" => class_362::build(class_362::Livery::RegioJet),
        "163_green" => class_362::build(class_362::Livery::PershingGreen),
        "163_cd" => class_362::build(class_362::Livery::PershingCeskeDrahy),
        "754_cd" => class_754::build(class_754::Livery::CeskeDrahy),
        "754_white" => class_754::build(class_754::Livery::WhiteCabs),
        "bpee_cd" => coach::build(coach::Livery::CeskeDrahy),
        "bdmpee_cd" => coach::build(coach::Livery::WithBicycles),
        "bmee_green" => coach::build(coach::Livery::Green),
        "bpmz_regiojet" => coach::build(coach::Livery::RegioJet { is_first: false }),
        "avmz_regiojet" => coach::build(coach::Livery::RegioJet { is_first: true }),
        "bmpz_cd" => comfort_jet::build(),
        "afmpz_cd" => comfort_jet::build_control_car(),
        "384_cd" => vectron::build(vectron::Livery::CeskeDrahy),
        "193_cd" => vectron::build(vectron::Livery::Cities),
        "193_db" => vectron::build(vectron::Livery::DbSchenker),
        "383_cdc" => vectron::build(vectron::Livery::Cargo),
        "388_cdc" => traxx::build(traxx::Livery::Cargo),
        "388_regiojet" => traxx::build(traxx::Livery::RegioJet),
        "810_cd" => class_810::build(false),
        "010_cd" => class_810::build(true),
        "814_cd" => regionova::build(regionova::Car::Motor),
        "914_cd" => regionova::build(regionova::Car::Control),
        "014_cd" => regionova::build(regionova::Car::TrioMiddle),
        "8142_cd" => regionova::build(regionova::Car::TrioFront),
        "8142_rear_cd" => regionova::build(regionova::Car::TrioRear),
        "742_red" => class_742::build(),
        "7427_cdc" => class_742_rebuilt::build(),
        "210_cdc" => class_210::build(class_210::Livery::Cargo),
        "210_red" => class_210::build(class_210::Livery::Red),
        "111_cdc" => class_210::build(class_210::Livery::Cargo111),
        "eas_cdc" => open_wagon::build(),
        "rmms_elzel" => flat_wagon::build(),
        "habbillns_cd" => covered_wagon::build(),
        "sgnss_cdc" => container_wagon::build(),
        "zacns_cdc" => tank_wagon::build(),
        _ => unreachable!("no model for {icon}"),
    }
}

/// How far writing is turned that is read from the front (1) or from behind (-1).
fn ahead(way: f32) -> f32 {
    if way > 0.0 { PI } else { 0.0 }
}

/// The same from the right (1) or from the left (-1).
fn aside(way: f32) -> f32 {
    way * FRAC_PI_2
}

/// Somewhere between two measures, always the same for the same seed.
fn between(random: &mut SeededRandom, from: f32, to: f32) -> f32 {
    lerp(from, to, random.sample() as f32)
}

/// Places in a row, up to but without the last measure.
fn steps(from: f32, step: f32, until: f32) -> impl Iterator<Item = f32> {
    iter::successors(Some(from), move |at| Some(at + step)).take_while(move |at| *at < until)
}

/// The logo of ČD Cargo: two brackets, each of its own colour.
fn cargo_logo(b: &mut ModelBuilder, place: Affine3A, width: f32, left: Color, right: Color) {
    b.picture(place, Picture::CargoLeft, width, left);
    b.picture(place, Picture::CargoRight, width, right);
}

const REGIO_JET_YELLOW: Color = Color::srgb(1.0, 0.72, 0.02);

/// The name of RegioJet after two bars. The place is where red becomes blue.
fn regio_jet_logo(b: &mut ModelBuilder, place: Affine3A, height: f32) {
    const RED: Color = Color::srgb(0.80, 0.13, 0.15);
    const SLANT: f32 = 0.13;
    let style = Style { slant: SLANT, ..Style::heavy() };
    b.write(place, "REGIO", height, RED, style.right());
    b.write(place, "JET", height, Color::srgb(0.13, 0.20, 0.52), style.left());
    // Measured on a straightened side of 388 204, as shares of the height.
    for bar in [-3.72, -3.44] {
        b.write(moved(place, bar * height, 0.0, 0.0), "|", 0.9 * height, RED, Style { width: 1.3, ..style });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::check_faces;

    #[test]
    fn every_vehicle_has_a_model() {
        for vehicle in every_vehicle() {
            let model = model_of(vehicle);
            let pantographs = model.pantograph.iter().flat_map(|p| [&p.lowered, &p.raised]);
            let parts = [&model.body, model.bogie]
                .into_iter()
                .chain(pantographs)
                .chain(model.load.iter().map(|load| &load.full));
            for (part, shapes) in parts.enumerate() {
                for (paint, shape) in shapes {
                    check_faces(&format!("{}, part {part}, {paint:?}", vehicle.icon), shape);
                }
            }
            assert_eq!(model.pantograph.is_some(), !vehicle.supplies.is_empty(), "{}", vehicle.icon);
            assert_eq!(model.load.is_some(), vehicle.load.is_some(), "{}", vehicle.icon);
        }
    }

    #[test]
    fn bodies_are_as_long_as_their_vehicles() {
        for vehicle in every_vehicle() {
            let reach = |(_, shape): &(_, crate::model::Shape)| shape.bounds().max().z.max(-shape.bounds().min().z);
            let longest = model_of(vehicle).body.iter().map(reach).fold(0.0, f32::max);
            let half = vehicle.length / 2.0;
            // Couplings inside a unit reach into the next car.
            assert!((-0.12..0.35).contains(&(longest - half)), "{}: {longest} and {half}", vehicle.icon);
        }
    }

    #[test]
    fn loads_stay_within_their_wagons() {
        for vehicle in every_vehicle() {
            for (_, shape) in model_of(vehicle).load.iter().flat_map(|load| &load.full) {
                let (min, max) = (shape.bounds().min(), shape.bounds().max());
                assert!(max.z.max(-min.z) < vehicle.length / 2.0 - 0.6, "{} has to be coupled", vehicle.icon);
                // The loading gauge is 3.15 m wide and 4.65 m high.
                assert!(max.x.max(-min.x) < 1.575 && max.y < 4.3 && min.y > 0.9, "{}", vehicle.icon);
            }
        }
    }

    #[test]
    fn no_two_faces_fight_for_one_place() {
        for vehicle in every_vehicle() {
            let model = model_of(vehicle);
            let looks = model.load.iter().flat_map(|load| [&load.empty, &load.full]);
            let looks = looks.map(|look| [&model.body[..], look].concat());
            for look in iter::once(model.body.clone()).chain(looks) {
                let flickers = flicker::find(&look);
                assert!(flickers.is_empty(), "{}: {:?}", vehicle.icon, &flickers[..flickers.len().min(4)]);
            }
        }
    }
}
