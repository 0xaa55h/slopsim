//! Trains that are divided and joined.

use crate::station::*;
use sim::math::{Vec2, sign};
use sim::trains::{Destination, Fleet, ORCHESTRION, REGIONOVA_TRIO, TRAILER_010, VehicleKind, find_uncoupling_problem};
use std::collections::BTreeMap;

fn middles(fleet: &Fleet, trains: &[i32]) -> Vec<Vec2> {
    let stances = trains.iter().flat_map(|id| fleet.stances_of(fleet.train(*id)));
    let mut middles: Vec<Vec2> = stances.map(|s| s.middle()).collect();
    middles.sort_by(|a, b| a.x.total_cmp(&b.x));
    middles
}

#[track_caller]
fn assert_same(a: &[Vec2], b: &[Vec2], margin: f32, what: &str) {
    let is_same = a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.distance(*b) < margin);
    assert!(is_same, "{what}: {a:?} and {b:?}");
}

/// The numbers of all vehicles from west to east, each with the way it faces on the map.
fn order(fleet: &Fleet) -> Vec<(i32, f32)> {
    let mut found = Vec::new();
    for train in fleet.trains().values() {
        for (stance, car) in fleet.stances_of(train).iter().zip(train.cars()) {
            let faced = if car.is_turned { stance.turned() } else { *stance };
            found.push((stance.middle().x, (car.id, sign(faced.front.x - faced.rear.x))));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, car)| car).collect()
}

fn send_to(s: &mut Station, train: i32, x: f32) -> bool {
    let there = s.spot(x);
    s.send(train, &there).is_valid() && arrive(s, train, 400.0)
}

/// Sends a train to fetch another, without waiting for it.
fn fetch(s: &mut Station, train: i32, other: i32) -> bool {
    let plan = s.plan_coupling(train, other);
    s.send(train, &plan.destination).is_valid()
}

fn is_joined(fleet: &Fleet) -> bool {
    fleet.trains().len() == 1
}

#[test]
fn uncoupling() {
    for east in [true, false] {
        let mut s = Station::new();
        let train = s.put(0.0, east, &[&ESO, &WAGON, &WAGON]);
        let before = middles(&s, &[train]);
        let wagons = s.uncouple(train, 1).expect("it can be divided");
        assert!(
            s.train(train).is_powered() && s.train(train).cars().len() == 1,
            "the locomotive stays the train it was"
        );
        assert!(
            !s.train(wagons).is_powered() && s.train(wagons).cars().len() == 2 && s.trains().len() == 2,
            "and leaves its wagons"
        );
        assert_same(&before, &middles(&s, &[train, wagons]), 0.02, "nothing moves when uncoupled");
        let last = s.uncouple(wagons, 1).expect("it can be divided");
        assert_same(&before, &middles(&s, &[train, wagons, last]), 0.02, "wagons can be parted too");
        assert!(send_to(&mut s, train, if east { 200.0 } else { -200.0 }));
        assert_eq!(s.train(train).notice(), Some("V cíli"), "the locomotive goes on alone");
        let left = if east { &before[..2] } else { &before[1..] };
        assert_same(left, &middles(&s, &[wagons, last]), 0.02, "and the wagons stay");
    }

    let mut s = Station::new();
    let train = s.put(0.0, true, &[&WAGON, &WAGON, &ESO]);
    assert!(send_to(&mut s, train, -200.0));
    let reversed = middles(&s, &[train]);
    let rest = s.uncouple(train, 2).expect("it can be divided");
    assert!(s.train(train).is_reversed() && *s.train(train).cars()[0].vehicle == ESO);
    assert_same(
        &reversed,
        &middles(&s, &[train, rest]),
        0.02,
        "a train that went backwards is divided in place as well",
    );
}

#[test]
fn running_around() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&ESO, &WAGON, &WAGON]);
    let locomotive = s.train(train).cars()[0].id;
    let wagons = s.uncouple(train, 1).expect("it can be divided");
    let stood = middles(&s, &[wagons]);
    assert!(send_to(&mut s, train, 500.0), "the locomotive leaves the station");
    assert!(send_to(&mut s, train, -500.0) && nose(&s, train).x < -490.0, "runs around its wagons on the other track");
    assert_same(&stood, &middles(&s, &[wagons]), 0.02, "without touching them");
    let plan = s.plan_coupling(train, wagons);
    assert!(
        plan.is_valid() && plan.reverses && plan.length > 400.0,
        "the way back to them is found ({:?})",
        plan.problem
    );
    s.send(train, &plan.destination);
    let mut fastest = 0.0_f32;
    let coupled = wait(&mut s, 400.0, |fleet| {
        if nose(fleet, train).x > -60.0 {
            fastest = fastest.max(speed(fleet.train(train)));
        }
        is_joined(fleet)
    });
    assert!(coupled, "it drives up to them and couples ({:?})", s.train(train).notice());
    assert!(fastest > 1.0 && fastest < 41.0, "slowly ({fastest} km/h)");
    let joined = s.train(train);
    assert_eq!(
        (joined.notice(), joined.trip(), joined.cars().len(), joined.speed()),
        (Some("Zapřaženo"), None, 3, 0.0)
    );
    assert!(s.control().routes().is_empty(), "then they are one train, and no route stays set");
    assert_same(&stood, &middles(&s, &[train])[1..], 0.1, "with the wagons where they were");
    assert_eq!(order(&s)[0].0, locomotive, "and the locomotive at the other end");
    assert!(send_to(&mut s, train, -800.0) && order(&s)[0].0 == locomotive, "and it pulls them away");
    let gone = middles(&s, &[train]);
    let length = gone[2].x - gone[0].x;
    assert!(length > 40.0 && length < 50.0);
}

/// Every way two trains can face each other.
#[test]
fn orientation() {
    for (east, other_east, x) in [true, false]
        .into_iter()
        .flat_map(|a| [true, false].map(|b| (a, b)))
        .flat_map(|(a, b)| [(a, b, -100.0), (a, b, 100.0)])
    {
        let what = format!("east {east}, {other_east}, from {x}");
        let mut s = Station::new();
        let train = s.put(x, east, &[&ESO, &WAGON]);
        let other = s.put(0.0, other_east, &[&WAGON, &ESO]);
        let before = order(&s);
        assert!(fetch(&mut s, train, other) && wait(&mut s, 200.0, is_joined), "{what}");
        assert_eq!(order(&s), before, "joined in order, all facing as before ({what})");
        let places = middles(&s, &[train]);
        let joined = s.train(train);
        let ends = (joined.cars()[0].vehicle.length + joined.cars()[3].vehicle.length) / 2.0;
        assert!((places[3].x - places[0].x - (joined.length() - ends)).abs() < 0.2, "buffer to buffer ({what})");
        let parted = s.uncouple(train, 2).expect("it can be divided");
        assert_same(&places, &middles(&s, &[train, parted]), 0.02, "and parted again");
        assert_eq!(order(&s), before, "{what}");
    }
}

/// Cars of a unit stay together, whichever way it faces.
#[test]
fn units() {
    for is_ahead in [true, false] {
        let mut s = Station::new();
        let unit = s.put(0.0, is_ahead, &REGIONOVA_TRIO.unit());
        let railcar = s.put(-150.0, true, &[&ORCHESTRION, &TRAILER_010]);
        assert!(fetch(&mut s, railcar, unit) && wait(&mut s, 200.0, is_joined), "a railcar fetches a unit");
        let cars = s.train(railcar).cars();
        assert_eq!(cars.len(), 5);
        let joined: Vec<bool> = cars.windows(2).map(|p| p[0].is_joined_to(&p[1])).collect();
        let first = joined.iter().position(|j| *j).expect("the unit is in it");
        assert_eq!(joined.iter().filter(|j| **j).count(), 2, "whose cars are still joined ({joined:?})");
        assert!(joined[first + 1]);
        for i in (1..5).filter(|i| joined[i - 1]) {
            assert!(
                s.uncouple(railcar, i).is_err() && s.train(railcar).cars().len() == 5,
                "it cannot be divided inside"
            );
        }
        let rest = s.uncouple(railcar, if first == 0 { 3 } else { 2 }).expect("it can be divided there");
        let is_whole = |id: i32| {
            let train = s.train(id);
            train.cars().len() == 3 && train.is_powered() && train.vehicles().all(|v| v.kind == VehicleKind::Railcar)
        };
        assert!(is_whole(rest) || is_whole(railcar), "but it can be left as a whole");
    }
}

#[test]
fn behind_signals() {
    let mut s = Station::new();
    let wagons = s.put(0.0, true, &[&WAGON, &WAGON]);
    let train = s.put(-900.0, true, &[&ESO]);
    assert!(fetch(&mut s, train, wagons) && wait(&mut s, 400.0, is_joined), "wagons beyond a main signal are reached");
    assert!(
        s.train(train).cars().len() == 3 && s.shows(s.entry) == "Stůj",
        "and the signal is at stop behind the train"
    );

    let mut s = Station::new();
    let wagons = s.put(850.0, true, &[&WAGON]);
    let train = s.put(500.0, true, &[&ESO]);
    assert!(fetch(&mut s, train, wagons) && wait(&mut s, 400.0, is_joined), "so are those beyond a block signal");
}

#[test]
fn refusals() {
    let mut s = Station::new();
    let wagons = s.put(0.0, true, &[&WAGON, &WAGON]);
    let train = s.put(-200.0, true, &[&ESO]);
    assert!(!s.plan_coupling(wagons, train).is_valid(), "wagons fetch nothing");
    assert!(!s.plan_coupling(train, train).is_valid(), "and no train fetches itself");
    assert!(find_uncoupling_problem(s.train(train)).is_some(), "a single vehicle cannot be divided");
    assert_eq!(find_uncoupling_problem(s.train(wagons)), None);
    fetch(&mut s, train, wagons);
    pass_time(&mut s, 5.0);
    assert!(find_uncoupling_problem(s.train(train)).is_some(), "nor can a moving train");
    s.remove(wagons);
    assert!(arrive(&mut s, train, 60.0));
    assert_eq!(s.train(train).notice(), Some("Vozy už tam nestojí"), "a train stops if what it was sent for is gone");
}

#[test]
fn trains_of_any_length() {
    let mut s = Station::new();
    s.lay(-1900.0, 300.0, 1900.0, 300.0);
    let [middle, before] = [0.0, -700.0].map(|x| s.at(x, 300.0));
    let wagons = put(&mut s, middle, true, &[&WAGON; 40]);
    let train = put(&mut s, before, true, &[&ESO]);
    assert!(fetch(&mut s, train, wagons));
    assert!(wait(&mut s, 200.0, is_joined), "{:?}", problem(&s, train));
    assert_eq!(s.train(train).cars().len(), 41);
    let from = nose(&s, train);
    let there = Destination::on_track(s.network(), s.at(-1500.0, 300.0));
    assert!(s.send(train, &there).is_valid() && arrive(&mut s, train, 400.0));
    assert!(from.distance(nose(&s, train)) > 100.0, "and it goes on with all of them");
}

/// Nothing of what a train had is lost or doubled when it is divided.
#[test]
fn numbers_of_vehicles() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&ESO, &WAGON, &WAGON]);
    s.uncouple(train, 2).expect("it can be divided");
    let mut seen = BTreeMap::new();
    for car in s.trains().values().flat_map(|t| t.cars()) {
        assert_eq!(seen.insert(car.id, ()), None, "each has its own number");
    }
    assert_eq!(seen.len(), 3);
    let there = Destination::joint(s.exit_main.node_id);
    assert!(s.send(train, &there).is_valid());
}
