//! Standing trains.

use crate::station::{EAST, at};
use sim::math::{Vec2, vec2, wrap};
use sim::signals::SignalType;
use sim::tracks::{TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, TrackPosition};
use sim::trains::*;
use std::collections::HashSet;
use std::f32::consts::PI;

const LOCOMOTIVE: &[Vehicle] = &[&ESO_ORIGINAL];

/// A 200 m straight and an arc.
fn line() -> Fleet {
    let mut network = TrackNetwork::new();
    let straight = TrackCurve::new(Vec2::ZERO, 0.0, 200.0, 0.0);
    let arc = TrackCurve::new(straight.end(), 0.0, 100.0, 1.0 / 200.0);
    let ends = (TrackAnchor::free(Vec2::ZERO), TrackAnchor::free(arc.end()));
    network.build(ends.0, ends.1, vec![straight, arc], TrackEquipment::default());
    Fleet::new(network)
}

fn on(fleet: &Fleet, x: f32) -> TrackPosition {
    at(fleet.network(), x, 0.0)
}

fn fits(fleet: &Fleet, x: f32) -> bool {
    fleet.find_problem(on(fleet, x), LOCOMOTIVE).is_none()
}

fn place(fleet: &mut Fleet, x: f32, forward: bool, vehicles: &[Vehicle]) -> i32 {
    fleet.place(on(fleet, x), forward, vehicles).expect("there is room")
}

fn stances(fleet: &Fleet, id: i32) -> Vec<Stance> {
    fleet.stances_of(fleet.train(id))
}

fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

#[test]
fn placing() {
    let mut fleet = line();
    let eso = place(&mut fleet, 50.0, true, LOCOMOTIVE);
    let stance = stances(&fleet, eso)[0];
    assert!(
        is_near(stance.front.distance(stance.rear), 8.3) && stance.front.x > stance.rear.x,
        "bogies stand 8.3 m apart, front first"
    );
    assert!(!fits(&fleet, 66.0) && fits(&fleet, 67.0), "the next one fits buffer to buffer, 16.8 m on");
    assert!(!fits(&fleet, 5.0), "none hangs over the end of the track");
    let turned = place(&mut fleet, 120.0, false, LOCOMOTIVE);
    let other = stances(&fleet, turned)[0];
    assert!(other.front.x < other.rear.x, "it can face the other way");
    assert_eq!(fleet.find(vec2(57.0, 1.0), 0.0).map(Train::id), Some(eso), "it is found by its outline");
    assert_eq!(fleet.find(vec2(75.0, 0.0), 0.0), None);
    fleet.remove(turned);

    // Signals, and splitting the track right under the locomotive.
    let signal = |fleet: &mut Fleet, x: f32, kind| {
        fleet.edit(|n| n.place_signal(&n.anchor_at(vec2(x, 0.0), 0.1), EAST, kind, 0, false))
    };
    let block = signal(&mut fleet, 20.0, SignalType::Block);
    let shows = |fleet: &Fleet| fleet.control().aspect_of(&block).describe();
    assert_eq!(
        (fleet.trains().len(), shows(&fleet).as_str()),
        (1, "Stůj"),
        "a locomotive holds the signal behind it at stop"
    );
    signal(&mut fleet, 52.0, SignalType::Distant);
    let front = |fleet: &Fleet| stances(fleet, eso)[0].front;
    assert!(front(&fleet).distance(stance.front) < 0.01, "it stays put when its track is split");
    assert_eq!(fleet.train(eso).way().len(), 2);
    fleet.edit(TrackNetwork::undo);
    assert!(front(&fleet).distance(stance.front) < 0.01, "and when that is undone");
    fleet.remove(eso);
    assert_ne!(shows(&fleet), "Stůj", "the signal clears once it is gone");
}

#[test]
fn curves_and_switches() {
    let mut fleet = line();
    let arc = fleet.network().segments().values().find(|s| !s.curve.is_straight()).expect("there is an arc").id;
    let id = fleet.place(TrackPosition::new(arc, 50.0), true, LOCOMOTIVE).expect("there is room");
    let bent = stances(&fleet, id)[0];
    let turn = wrap(bent.front_heading - bent.rear_heading, -PI, PI).abs();
    assert!(is_near(turn, 8.3 / 200.0), "each bogie follows the curve");
    fleet.edit(|n| n.remove(&n.segments().keys().copied().collect::<Vec<i32>>()));
    assert!(fleet.trains().is_empty(), "without track there is no locomotive");

    let mut fleet = line();
    let branch = TrackCurve::new(vec2(100.0, 0.0), 0.0, 80.0, -1.0 / 200.0);
    fleet.edit(|n| {
        n.build(
            n.anchor_at(branch.start, 0.1),
            TrackAnchor::free(branch.end()),
            vec![branch],
            TrackEquipment::default(),
        )
    });
    assert!(!fits(&fleet, 97.0) && fits(&fleet, 85.0), "none can be put across a switch");
}

#[test]
fn several_vehicles() {
    let mut fleet = line();
    let pair = place(&mut fleet, 50.0, true, &[&ESO_REGIOJET, &ESO_CESKE_DRAHY]);
    let middles: Vec<f32> = stances(&fleet, pair).iter().map(|s| s.middle().x).collect();
    assert!(
        is_near(middles[0], 58.4) && is_near(middles[1], 41.6),
        "vehicles stand buffer to buffer, first one leading"
    );
    for x in [40.0, 60.0] {
        assert_eq!(fleet.find(vec2(x, 0.0), 0.0).map(Train::id), Some(pair), "a train is found by any vehicle");
    }
    assert!(!fits(&fleet, 75.0) && fits(&fleet, 76.0), "its whole length is taken");
    assert!(fleet.find_problem(on(&fleet, 150.0), &[]).is_some(), "an empty train cannot be placed");

    let mut fleet = line();
    let express = place(&mut fleet, 80.0, true, &[&VECTRON, &BMPZ, &BMPZ]);
    let train = fleet.train(express);
    assert!(
        (train.length() - 71.98).abs() < 0.01 && train.top_speed() == 230,
        "a ComfortJet train is made for 230 km/h"
    );
}

#[test]
fn catalogue() {
    for vehicle in every_vehicle() {
        let (kind, name) = (vehicle.kind, vehicle.name());
        assert!(
            vehicle.pivot_spacing < vehicle.length && vehicle.is_powered() == (vehicle.pull > 0.0),
            "{name} makes sense"
        );
        let is_locomotive = matches!(kind, VehicleKind::Electric | VehicleKind::Diesel);
        assert!(kind == VehicleKind::Railcar || vehicle.is_powered() == is_locomotive, "{name}");
        assert_eq!(
            kind == VehicleKind::Electric,
            !vehicle.supplies.is_empty(),
            "electric ones know their voltages: {name}"
        );
        assert_eq!(vehicle.is_powered(), vehicle.purpose.is_empty(), "wagons know their purpose: {name}");
        assert_eq!(vehicle_named(vehicle.icon), Some(vehicle), "each has its own picture: {name}");
    }
    let icons: HashSet<&str> = every_vehicle().map(|v| v.icon).collect();
    assert_eq!(icons.len(), every_vehicle().count());

    for vehicle in ALL_VEHICLES {
        let unit = vehicle.unit();
        assert!(!vehicle.is_joined_ahead && !unit[unit.len() - 1].is_joined_behind, "units are complete");
        assert!(unit.windows(2).all(|p| Car::new(p[0]).is_joined_to(&Car::new(p[1]))), "units are complete");
    }
}

#[test]
fn trains_are_driven_from_their_cabs() {
    let cabs = |vehicle: Vehicle| [vehicle.has_cab_at(true), vehicle.has_cab_at(false)];
    assert_eq!(cabs(&ESO_ORIGINAL), [true, true]);
    assert_eq!(cabs(&BPEE), [false, false]);
    assert_eq!(cabs(&AFMPZ), [true, false], "coaches are coupled behind a control car");
    let regionova = REGIONOVA_814.unit();
    assert_eq!(cabs(regionova[0]), [true, false]);
    assert_eq!(cabs(regionova[1]), [false, true], "the other end of the unit");
}

#[test]
fn specifications() {
    let text = PERSHING_GREEN.specification();
    let expected = "pod trolejí 3 kV\nNejvýš 120 km/h, výkon 3\u{a0}480 kW, tah 285 kN\nDélka 16,8 m, hmotnost 85 t";
    assert!(text.contains(expected), "{text}");
    let text = REGIONOVA_TRIO.unit_specification();
    assert!(text.contains("o 3 vozech"), "{text}");
    assert!(text.contains("výkon 484 kW, tah 66 kN\nDélka 42,4 m, hmotnost 62,3 t"), "{text}");
}
