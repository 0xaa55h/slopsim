//! Wagons that are loaded and unloaded.

use crate::station::*;
use sim::saves::{SaveError, SavedGame};
use sim::trains::{BPEE, FLAT_WAGON, Fleet, KOCOUR, OPEN_WAGON, VehicleKind, every_vehicle};

fn loads(fleet: &Fleet, train: i32) -> Vec<bool> {
    fleet.train(train).cars().iter().map(|car| car.is_loaded).collect()
}

fn reload(fleet: &Fleet) -> Fleet {
    let mut other = Fleet::default();
    SavedGame::read(&SavedGame::of(None, fleet).write()).expect("a good file is read").play(&mut other);
    other
}

#[test]
fn a_load_makes_a_train_heavier() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&KOCOUR, &OPEN_WAGON, &FLAT_WAGON]);
    let empty = s.train(train).mass();
    let second = s.train(train).cars()[1].id;
    assert_eq!(s.set_loaded(train, Some(second), true), Ok(()));
    assert_eq!(loads(&s, train), [false, true, false]);
    assert!((s.train(train).mass() - empty - 58.0).abs() < 0.01, "coal weighs 58 t");
    assert!((s.train(train).cars()[1].mass() - 79.96).abs() < 0.01);
    assert_eq!(s.set_loaded(train, None, true), Ok(()));
    assert_eq!(loads(&s, train), [false, true, true], "a locomotive carries nothing");
    assert!((s.train(train).mass() - empty - 108.0).abs() < 0.01, "logs weigh 50 t");
    assert_eq!(s.set_loaded(train, None, false), Ok(()));
    assert!((s.train(train).mass() - empty).abs() < 0.01);
}

#[test]
fn a_loaded_train_pulls_away_more_slowly() {
    let speed_after = |is_loaded: bool| {
        let mut s = Station::new();
        let vehicles = [&[&KOCOUR as sim::trains::Vehicle][..], &[&OPEN_WAGON; 6]].concat();
        let train = s.put(-100.0, true, &vehicles);
        s.set_loaded(train, None, is_loaded).expect("it stands");
        let there = s.spot(-480.0);
        assert!(s.send(train, &there).is_valid());
        let mut fastest: f32 = 0.0;
        for _ in 0..200 {
            s.advance(0.1);
            fastest = fastest.max(s.train(train).speed());
        }
        fastest
    };
    let (empty, loaded) = (speed_after(false), speed_after(true));
    assert!(loaded > 0.0 && loaded < empty * 0.8, "{loaded} and {empty} m/s");
}

#[test]
fn only_standing_wagons_are_loaded() {
    let mut s = Station::new();
    let train = s.put(-200.0, true, &[&KOCOUR, &OPEN_WAGON]);
    let there = s.spot(-440.0);
    assert!(s.send(train, &there).is_valid());
    while s.train(train).speed() == 0.0 {
        s.advance(0.1);
    }
    assert!(s.set_loaded(train, None, true).is_err());
    assert_eq!(loads(&s, train), [false, false]);
    let coaches = s.put(200.0, true, &[&BPEE]);
    assert!(s.set_loaded(coaches, None, true).is_err(), "coaches carry no goods");
}

#[test]
fn loads_stay_with_their_wagons() {
    let mut s = Station::new();
    let train = s.put(0.0, true, &[&KOCOUR, &OPEN_WAGON, &FLAT_WAGON]);
    let last = s.train(train).cars()[2].id;
    s.set_loaded(train, Some(last), true).expect("it stands");
    let revision = s.revision();
    let wagons = s.uncouple(train, 2).expect("it can be divided");
    assert_eq!((loads(&s, train), loads(&s, wagons)), (vec![false, false], vec![true]));
    assert!(s.revision() > revision);
    assert!((s.train(wagons).mass() - 70.26).abs() < 0.01);
    let other = reload(&s);
    assert_eq!((loads(&other, train), loads(&other, wagons)), (vec![false, false], vec![true]));
    assert!((other.train(wagons).mass() - 70.26).abs() < 0.01, "a saved load weighs the same");

    let plan = s.plan_coupling(train, wagons);
    assert!(s.send(train, &plan.destination).is_valid());
    assert!(arrive(&mut s, train, 400.0));
    let id = *s.trains().keys().next().expect("there is one");
    assert_eq!((s.trains().len(), s.train(id).cars().iter().filter(|car| car.is_loaded).count()), (1, 1));
}

#[test]
fn saved_loads_are_checked() {
    let mut s = Station::new();
    s.put(0.0, true, &[&BPEE]);
    let text = SavedGame::of(None, &s).write();
    assert!(!text.contains("IsLoaded"), "empty ones look as they always did");
    let broken = text.replace("\"IsTurned\":false", "\"IsTurned\":false,\"IsLoaded\":true");
    assert_ne!(broken, text);
    assert_eq!(SavedGame::read(&broken).err(), Some(SaveError::Broken));
}

#[test]
fn freight_wagons_and_nothing_else_have_a_load() {
    for vehicle in every_vehicle() {
        assert_eq!(vehicle.load.is_some(), vehicle.kind == VehicleKind::Freight, "{}", vehicle.icon);
    }
}
