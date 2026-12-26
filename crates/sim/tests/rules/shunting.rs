//! Shunting, and how it differs from trains (SŽ D1, articles 6, 237, 238 and 247).

use crate::station::*;
use sim::math::vec2;
use sim::signals::{SignalType, TrackSignal, limit_signs};
use sim::trains::{Destination, Fleet, REGIONOVA_814, SavedTrip, TripKind};

const WHITE: &str = "Posun dovolen";

/// The station with an entry signal at its eastern end too, so that it is known where it ends.
fn closed() -> (Station, TrackSignal) {
    let mut s = Station::new();
    let east_entry = s.signal(480.0, 0.0, WEST, SignalType::Entry);
    (s, east_entry)
}

fn x(fleet: &Fleet, train: i32) -> f32 {
    nose(fleet, train).x
}

fn fetch(s: &mut Station, train: i32, other: i32) {
    let plan = s.plan_coupling(train, other);
    assert_eq!(plan.kind, TripKind::Shunting);
    assert!(s.send(train, &plan.destination).is_valid());
}

fn is_joined(fleet: &Fleet) -> bool {
    fleet.trains().len() == 1
}

fn at_signal(signal: TrackSignal) -> Destination {
    Destination::joint(signal.node_id)
}

#[test]
fn from_the_line_it_is_a_train_up_to_the_first_signal_inside() {
    let (mut s, _) = closed();
    let inner = s.signal(-100.0, 0.0, EAST, SignalType::Route);
    let wagons = s.put(180.0, true, &[&WAGON]);
    let train = s.put(-900.0, true, &[&ESO]);
    fetch(&mut s, train, wagons);
    let (mut before, mut inside, mut last, mut whites) = (0.0_f32, 0.0_f32, 0.0_f32, [false; 2]);
    let (entry, there) = (s.entry, 180.0 - WAGON.length / 2.0);
    let arrived = wait(&mut s, 300.0, |fleet| {
        if is_joined(fleet) {
            return true;
        }
        let (at, now) = (x(fleet, train), speed(fleet.train(train)));
        let is_shunting = fleet.train(train).trip().unwrap().is_shunting;
        assert_eq!(is_shunting, at > -100.0, "at {at}");
        if at < -100.0 {
            before = before.max(now);
        } else {
            inside = inside.max(now);
            assert_eq!(fleet.train(train).allowed_speed(), 40);
        }
        if at > there - 11.0 {
            last = last.max(now);
        }
        for (white, signal) in whites.iter_mut().zip([entry, inner]) {
            *white |= fleet.control().aspect_of(&signal).describe() == WHITE;
        }
        false
    });
    assert!(arrived, "it fetches them ({:?})", problem(&s, train));
    assert!(before > 80.0 && inside > 38.0 && inside < 40.1, "{before} and {inside} km/h");
    assert!(last > 3.0 && last < 5.6, "{last} km/h at the wagons");
    assert_eq!(whites, [false, true], "only the inner signal shows white");
}

/// The train used to wait for ever there.
#[test]
fn past_a_shunting_signal_to_the_wagons() {
    let (mut s, _) = closed();
    s.signal(-100.0, 0.0, EAST, SignalType::Route);
    let shunt = s.signal(50.0, 0.0, EAST, SignalType::Shunting);
    let wagons = s.put(180.0, true, &[&WAGON]);
    let train = s.put(-900.0, true, &[&ESO]);
    fetch(&mut s, train, wagons);
    let mut is_white = false;
    let arrived = wait(&mut s, 300.0, |fleet| {
        is_white |= fleet.control().aspect_of(&shunt).describe() == WHITE;
        is_joined(fleet)
    });
    assert!(arrived && is_white, "{:?}", problem(&s, train));
    assert!(s.control().routes().is_empty(), "no route is left");
}

/// Also if the entry signal is the last one before them, and the shunting signal stands behind it.
#[test]
fn an_entry_signal_calls_on_to_wagons() {
    let (mut s, _) = closed();
    s.signal(50.0, 0.0, EAST, SignalType::Shunting);
    let wagons = s.put(180.0, true, &[&WAGON]);
    let train = s.put(-900.0, true, &[&ESO]);
    fetch(&mut s, train, wagons);
    let entry = s.entry;
    let (mut is_called, mut fastest) = (false, 0.0_f32);
    let arrived = wait(&mut s, 300.0, |fleet| {
        let aspect = fleet.control().aspect_of(&entry).describe();
        assert_ne!(aspect, WHITE);
        is_called |= aspect == "Přivolávací návěst";
        if !is_joined(fleet) && x(fleet, train) > -590.0 {
            fastest = fastest.max(speed(fleet.train(train)));
        }
        is_joined(fleet)
    });
    assert!(arrived && is_called, "{:?}", problem(&s, train));
    assert!(fastest < 40.1, "{fastest} km/h on sight");
}

#[test]
fn wagons_on_open_line_are_fetched() {
    let (mut s, _) = closed();
    let wagons = s.put(850.0, true, &[&WAGON]);
    let train = s.put(0.0, true, &[&ESO]);
    fetch(&mut s, train, wagons);
    let arrived = wait(&mut s, 300.0, |fleet| {
        assert!(is_joined(fleet) || !fleet.train(train).trip().unwrap().is_shunting, "it stays a train");
        is_joined(fleet)
    });
    assert!(arrived, "{:?}", problem(&s, train));
}

#[test]
fn it_waits_at_blue() {
    let (mut s, _) = closed();
    let shunt = s.signal(50.0, 0.0, EAST, SignalType::Shunting);
    // It divides the track beyond, of which only the last piece may be taken.
    s.signal(150.0, 0.0, WEST, SignalType::Shunting);
    let beyond = s.segment_at(100.0);
    s.occupy(beyond, true);
    let train = s.put(-200.0, true, &[&ESO]);
    let exit = at_signal(s.exit_main);
    assert!(s.send_as(train, &exit, TripKind::Shunting).is_valid());
    pass_time(&mut s, 90.0);
    assert!((x(&s, train) - 45.0).abs() < 0.5, "it stands at {}", x(&s, train));
    assert_eq!(s.shows(shunt), "Posun zakázán");
    s.occupy(beyond, false);
    assert!(arrive(&mut s, train, 200.0), "{:?}", problem(&s, train));
}

#[test]
fn a_pushed_train_is_slower() {
    let (mut s, _) = closed();
    let exit = at_signal(s.exit_main);
    let fastest_of = |s: &mut Station, vehicles: &[sim::trains::Vehicle], turns: bool| {
        let train = s.put(-150.0, !turns, vehicles);
        let plan = s.send_as(train, &exit, TripKind::Shunting);
        assert!(plan.is_valid() && plan.reverses == turns, "{:?}", plan.problem);
        let mut fastest = 0.0_f32;
        assert!(follow(s, train, 200.0, |fleet| fastest = fastest.max(speed(fleet.train(train)))));
        s.remove(train);
        fastest.round()
    };
    assert_eq!(fastest_of(&mut s, &[&ESO, &WAGON], false), 40.0, "pulled");
    assert_eq!(fastest_of(&mut s, &[&ESO, &WAGON], true), 30.0, "pushed");
    let unit = REGIONOVA_814.unit();
    assert_eq!(fastest_of(&mut s, &unit, true), 40.0, "driven from its control car");
}

#[test]
fn it_stops_before_vehicles_that_are_in_the_way() {
    let (mut s, _) = closed();
    s.put(180.0, true, &[&WAGON]);
    let train = s.put(-200.0, true, &[&ESO]);
    let exit = at_signal(s.exit_main);
    // The loop does not lead to this signal.
    assert!(s.send_as(train, &exit, TripKind::Shunting).is_valid());
    assert!(arrive(&mut s, train, 200.0), "{:?}", problem(&s, train));
    let gap = 180.0 - WAGON.length / 2.0 - x(&s, train);
    assert!((gap - 5.0).abs() < 0.5, "{gap} m are left");
    assert_eq!(s.train(train).notice(), Some("Dojel ke stojícím vozům"));
}

#[test]
fn the_usual_kind_follows_from_the_destination() {
    let (mut s, _) = closed();
    let shunt = s.signal(50.0, 0.0, EAST, SignalType::Shunting);
    let train = s.put(-200.0, true, &[&ESO]);
    let kind = |to: &Destination| s.plan_trip(train, to).kind;
    assert_eq!(kind(&at_signal(shunt)), TripKind::Shunting);
    assert_eq!(kind(&at_signal(s.exit_main)), TripKind::Train);
    assert_eq!(kind(&s.spot(100.0)), TripKind::Train);
    assert_eq!(s.plan_trip_as(train, &at_signal(shunt), TripKind::Train).kind, TripKind::Train);
    assert_eq!(s.plan_trip_as(train, &s.spot(100.0), TripKind::Shunting).kind, TripKind::Shunting);
}

#[test]
fn shunting_ends_at_the_limit_sign() {
    let (mut s, _) = closed();
    let signs = limit_signs::plan(s.network());
    assert_eq!(signs.len(), 3, "one for each entry signal");
    let sign = signs.iter().find(|sign| sign.on_track.distance(vec2(430.0, 0.0)) < 0.1).expect("50 m before it");
    assert!(sign.heading.cos() > 0.99, "it faces those who leave");

    let train = s.put(0.0, true, &[&ESO]);
    let refused = |s: &Station, to: f32| s.plan_trip_as(train, &s.spot(to), TripKind::Shunting).problem;
    assert_eq!(refused(&s, 425.0), None);
    assert_eq!(refused(&s, 440.0).as_deref(), Some("Posun smí jen k označníku"));
    assert_eq!(refused(&s, 850.0).as_deref(), Some("Na trať se neposunuje"));
    assert!(s.plan_trip(train, &s.spot(850.0)).is_valid(), "trains go there");
    let there = s.spot(425.0);
    s.send_as(train, &there, TripKind::Shunting);
    assert!(arrive(&mut s, train, 200.0) && (x(&s, train) - 425.0).abs() < 0.5, "{:?}", problem(&s, train));
}

#[test]
fn a_shunting_signal_can_be_the_limit() {
    let mut s = Station::new();
    s.signal(560.0, 0.0, WEST, SignalType::Entry);
    let shunt = s.signal(450.0, 0.0, EAST, SignalType::Shunting);
    assert!(!limit_signs::plan(s.network()).iter().any(|sign| (sign.on_track.x - 510.0).abs() < 1.0));
    let train = s.put(0.0, true, &[&ESO]);
    assert_eq!(s.plan_trip(train, &at_signal(shunt)).kind, TripKind::Shunting);
    let beyond = s.plan_trip_as(train, &s.spot(480.0), TripKind::Shunting);
    assert_eq!(beyond.problem.as_deref(), Some("Posun smí jen k označníku"));
}

#[test]
fn saved_games_remember_it() {
    let (mut s, _) = closed();
    let train = s.put(-200.0, true, &[&ESO]);
    let exit = at_signal(s.exit_main);
    s.send_as(train, &exit, TripKind::Shunting);
    pass_time(&mut s, 5.0);
    let trip = s.save().trains[0].trip.clone().expect("it is under way");
    assert!(trip.is_shunting && trip.kind == Some(TripKind::Shunting));

    let mut text = serde_json::to_value(&trip).unwrap();
    assert_eq!(serde_json::from_value::<SavedTrip>(text.clone()).unwrap(), trip);
    let known = text.as_object_mut().unwrap();
    known.remove("Kind");
    known.remove("IsShunting");
    let older: SavedTrip = serde_json::from_value(text).expect("games from before still load");
    assert!(older.kind.is_none() && !older.is_shunting);
}

/// Once it was past the entry signal, it used to take itself for shunting again, and waited at the shunting signal
/// for the route it had set past it.
#[test]
fn out_of_the_station_it_stays_a_train() {
    let (mut s, _) = closed();
    for (x, kind) in [(-750.0, SignalType::Route), (-850.0, SignalType::Shunting), (-980.0, SignalType::Route)] {
        s.signal(x, 0.0, WEST, kind);
    }
    let train = s.put(-450.0, false, &[&ESO]);
    let there = s.spot(-950.0);
    let plan = s.send_as(train, &there, TripKind::Shunting);
    assert!(plan.is_valid(), "{:?}", plan.problem);
    pass_time(&mut s, 20.0);
    assert!(x(&s, train) < -600.0 && x(&s, train) > -850.0, "it is at {}", x(&s, train));
    let text = serde_json::to_string(&s.save()).unwrap();
    assert!(arrive(&mut s, train, 200.0), "{:?}", problem(&s, train));
    assert!(text.contains("IsOutside"), "saved games remember it");
}
