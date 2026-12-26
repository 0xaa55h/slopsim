//! Trains that drive to a destination.

use crate::station::*;
use sim::math::{min_by_key, vec2};
use sim::signals::{SignalAspect, SignalType, TrackSignal};
use sim::stations::{PlatformWish, StationStyle, plan_platform};
use sim::tracks::{TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, TrackTravel};
use sim::trains::{Destination, Fleet, TripKind, VECTRON, Vehicle, VehicleType};

const ARRIVED: Option<&str> = Some("V cíli");

fn to_signal(signal: TrackSignal) -> Destination {
    Destination::joint(signal.node_id)
}

/// Where the train's leading end is.
fn x(fleet: &Fleet, id: i32) -> f32 {
    nose(fleet, id).x
}

#[test]
fn to_a_signal() {
    let mut s = Station::new();
    let train = s.put(-900.0, true, &[&ESO]);
    let (entry, there) = (s.entry, to_signal(s.exit_main));
    let plan = s.send(train, &there);
    assert!(
        plan.is_valid() && !plan.reverses && (plan.length - (1150.0 - 8.4 - 10.0)).abs() < 1.0,
        "a trip to a signal is planned"
    );
    let mut fastest = 0.0_f32;
    let (mut saw_route, mut passed) = (false, false);
    assert!(follow(&mut s, train, 120.0, |fleet| {
        fastest = fastest.max(speed(fleet.train(train)));
        saw_route |= fleet.control().route_from(entry.id).is_some();
        passed |= x(fleet, train) > -590.0 && fleet.control().aspect_of(&entry).describe() != "Stůj";
    }));
    assert_eq!(s.train(train).notice(), ARRIVED);
    assert!((x(&s, train) - 240.0).abs() < 0.1, "it stops 10 m before the signal ({})", x(&s, train));
    assert!(fastest > 90.0 && fastest <= 140.01, "at up to {fastest} km/h");
    assert!(saw_route && !passed && s.control().routes().is_empty(), "its route is set, closed behind it and released");
    assert!(!s.plan_trip(train, &there).is_valid(), "it is there already");

    let end = Destination::joint(s.node_at(1500.0));
    s.send(train, &end);
    assert!(
        arrive(&mut s, train, 200.0) && (x(&s, train) - 1495.0).abs() < 0.1,
        "past block signals to the end of the track"
    );
    assert!(
        s.control().routes().is_empty() && s.shows(s.block1) == "Opakování návěsti Výstraha",
        "leaving the line free"
    );

    let mut s = Station::new();
    let wagon = s.put(-900.0, true, &[&WAGON]);
    assert!(!s.plan_trip(wagon, &there).is_valid(), "wagons alone do not go anywhere");
}

#[test]
fn boards() {
    let mut s = Station::new();
    s.board(-300.0, 0.0, 60);
    s.board(0.0, 0.0, 100);
    let train = s.put(-850.0, true, &[&ESO, &WAGON, &WAGON, &WAGON, &WAGON]);
    let length = s.train(train).length();
    let there = to_signal(s.block1);
    s.send(train, &there);
    let (mut before, mut slow, mut after) = (0.0_f32, 0.0_f32, 0.0_f32);
    follow(&mut s, train, 200.0, |fleet| {
        let nose = x(fleet, train);
        let fastest = if nose < -300.0 {
            &mut before
        } else if nose < length {
            &mut slow
        } else {
            &mut after
        };
        *fastest = fastest.max(speed(fleet.train(train)));
    });
    assert!(
        before > 75.0 && slow <= 60.5 && after > 75.0 && after < 100.5,
        "a board holds for the whole train: {before}, {slow}, {after} km/h"
    );
}

#[test]
fn heavy_trains_are_slower() {
    let seconds = |vehicles: &[Vehicle]| {
        let mut s = Station::new();
        let train = s.put(-850.0, true, vehicles);
        let there = to_signal(s.exit_main);
        s.send(train, &there);
        let mut ticks = 0;
        assert!(wait(&mut s, 100.0, |fleet| {
            ticks += 1;
            speed(fleet.train(train)) > 70.0
        }));
        ticks as f32 * TICK
    };
    let (light, heavy) = (seconds(&[&ESO]), seconds(&[&ESO, &WAGON, &WAGON, &WAGON, &WAGON, &WAGON]));
    assert!(light < heavy && heavy < 60.0, "{light} and {heavy} s to 70 km/h");
}

/// More than 160 km/h needs ETCS, a fast train and gentle curves.
#[test]
fn fast_trains() {
    static EXPRESS: VehicleType = VehicleType { supplies: &[], ..VECTRON };
    let fastest = |etcs: bool, radius: Option<f32>| {
        let mut network = TrackNetwork::new();
        let mut curves = vec![TrackCurve::new(vec2(-1500.0, 0.0), 0.0, 5000.0, 0.0)];
        curves.extend(radius.map(|radius| TrackCurve::new(curves[0].end(), 0.0, 1500.0, 1.0 / radius)));
        let (start, end) = (curves[0].start, curves[curves.len() - 1].end());
        let equipment = TrackEquipment { etcs, ..TrackEquipment::default() };
        network.build(TrackAnchor::free(start), TrackAnchor::free(end), curves, equipment);
        network.place_signal(&network.anchor_at(vec2(-1450.0, 0.0), 1.0), EAST, SignalType::SpeedBoard, 200, false);
        let last = min_by_key(network.nodes().values(), |n| n.position.distance(end)).expect("there are joints").id;
        let mut fleet = Fleet::new(network);
        let place = at(fleet.network(), -1480.0, 0.0);
        let train = fleet.place(place, true, &[&EXPRESS]).expect("there is room");
        fleet.send(train, &Destination::joint(last));
        let mut fastest = 0.0_f32;
        follow(&mut fleet, train, 200.0, |fleet| {
            if radius.is_none() || x(fleet, train) > 3500.0 {
                fastest = fastest.max(speed(fleet.train(train)));
            }
        });
        fastest
    };
    let (plain, equipped) = (fastest(false, None), fastest(true, None));
    assert!(
        (plain - 160.0).abs() < 1.0 && (equipped - 200.0).abs() < 1.0,
        "200 km/h only with ETCS ({plain} and {equipped})"
    );
    let bend = fastest(true, Some(1400.0));
    assert!(bend > 145.0 && bend <= 160.5, "and not in a bend of 1400 m ({bend})");

    // A switch for 170 km/h: lights cannot show that, the driver knows it.
    let etcs = TrackEquipment::default().with_etcs();
    let mut fork = line(&[(1000.0, etcs)]);
    let leg = TrackCurve::new(vec2(300.0, 0.0), 0.0, 300.0, 1.0 / 3500.0);
    fork.build(fork.anchor_at(leg.start, 0.1), TrackAnchor::free(leg.end()), vec![leg], etcs);
    let curved = fork.segments().values().find(|s| !s.curve.is_straight()).expect("there is a leg").id;
    let fleet = Fleet::new(fork);
    assert_eq!(SignalAspect::speed_for_radius(3500.0), 0);
    assert_eq!(fleet.control().speed_on(TrackTravel::new(curved, true)), 170, "a fast switch still has its limit");
}

#[test]
fn detours() {
    let mut s = Station::new();
    s.put(100.0, true, &[&ESO]);
    let train = s.put(-900.0, true, &[&ESO]);
    let there = to_signal(s.block1);
    assert!(s.send(train, &there).is_valid(), "a trip can pass a station with a train in it");
    let mut used_loop = false;
    let mut fastest = 0.0_f32;
    let arrived = follow(&mut s, train, 300.0, |fleet| {
        used_loop |= nose(fleet, train).y > 14.0;
        let mut way = fleet.train(train).way().iter();
        if way.any(|w| !fleet.network().curve(w.travel.segment_id).is_straight()) {
            fastest = fastest.max(speed(fleet.train(train)));
        }
    });
    let curves = s.network().segments().values().filter(|x| !x.curve.is_straight());
    let allowed = curves.map(|x| SignalAspect::speed_for_radius(x.curve.radius())).min().expect("there are curves");
    assert!(arrived && used_loop && s.train(train).notice() == ARRIVED, "it goes round it through the loop");
    assert!(fastest <= allowed as f32 + 0.5, "no faster than the switches allow ({fastest} of {allowed} km/h)");

    // The way is taken only after the train has set off.
    let mut s = Station::new();
    let train = s.put(-950.0, true, &[&ESO]);
    s.send(train, &there);
    s.put(100.0, true, &[&ESO]);
    assert!(
        arrive(&mut s, train, 300.0) && s.train(train).notice() == ARRIVED,
        "it finds another way when its own is taken later"
    );
}

#[test]
fn following() {
    let mut s = Station::new();
    let first = s.put(0.0, true, &[&ESO, &WAGON, &WAGON]);
    let second = s.put(-700.0, true, &[&ESO]);
    let (far, block) = (to_signal(s.far_entry), to_signal(s.block2));
    s.send(first, &far);
    s.send(second, &block);
    let gap = |fleet: &Fleet| x(fleet, first) - fleet.train(first).length() - x(fleet, second);
    let mut closest = f32::INFINITY;
    assert!(wait(&mut s, 400.0, |fleet| {
        closest = closest.min(gap(fleet));
        is_done(fleet, first) && is_done(fleet, second)
    }));
    assert_eq!((s.train(first).notice(), s.train(second).notice()), (ARRIVED, ARRIVED), "two trains follow each other");
    assert!(closest > 50.0, "never close ({closest} m)");

    s.send(second, &far);
    pass_time(&mut s, 60.0);
    assert!(s.train(second).speed() == 0.0 && x(&s, second) < 1000.0, "one waits for the block to clear");
    assert!(problem(&s, second).is_some(), "and says why");
    let end = Destination::joint(s.node_at(1500.0));
    s.send(first, &end);
    assert!(arrive(&mut s, second, 200.0) && s.train(second).notice() == ARRIVED, "and goes on once it has");

    // Without any signal between them.
    let mut s = Station::new();
    s.put(1450.0, true, &[&ESO]);
    let second = s.put(1410.0, true, &[&ESO]);
    s.send(second, &end);
    pass_time(&mut s, 30.0);
    assert_eq!(s.train(second).speed(), 0.0);
    assert!((x(&s, second) - (1450.0 - 8.4 - 5.0)).abs() < 0.1, "it does not run into a train standing ahead");
}

#[test]
fn opposing() {
    let mut s = Station::new();
    s.signal(850.0, 0.0, WEST, SignalType::Block);
    let west_entry = s.signal(600.0, 0.0, WEST, SignalType::Entry);
    let west_exit = s.signal(-450.0, 0.0, WEST, SignalType::Exit);
    let eastbound = s.put(100.0, true, &[&ESO]);
    let westbound = s.put(1450.0, false, &[&ESO]);
    let there = to_signal(s.far_entry);
    assert!(s.send(eastbound, &there).is_valid(), "one way over a single line");
    s.advance(1.0);
    assert!(s.send(westbound, &to_signal(west_entry)).is_valid(), "and one the other way");
    arrive(&mut s, eastbound, 200.0);
    assert_eq!(s.train(eastbound).notice(), ARRIVED);
    let waiting = s.train(westbound);
    assert!(
        waiting.speed() == 0.0 && waiting.trip().is_some() && x(&s, westbound) > 1400.0,
        "the later one waits in its station"
    );
    assert!(west_exit.is_controlled(), "both keep their places");
}

#[test]
fn reversing() {
    let mut s = Station::new();
    let west = s.signal(-450.0, 0.0, WEST, SignalType::Exit);
    let train = s.put(100.0, true, &[&ESO, &WAGON]);
    let before = s.stances_of(s.train(train));
    let plan = s.send(train, &to_signal(west));
    let after = s.stances_of(s.train(train));
    assert!(
        plan.is_valid() && plan.reverses && s.train(train).is_reversed(),
        "a train goes back if its destination lies there"
    );
    for (a, b) in before.iter().zip(&after) {
        assert!(a.front.distance(b.front) < 0.01 && a.rear.distance(b.rear) < 0.01, "changing direction moves nothing");
    }
    // Any farther from it, and its end would stand on the switch at -400.
    let place = -400.0 - s.train(train).length();
    assert!(arrive(&mut s, train, 200.0) && (x(&s, train) - place).abs() < 0.1, "and stops at that signal");
    let stances = s.stances_of(s.train(train));
    assert!(stances[0].middle().x > stances[1].middle().x, "with the vehicles in the same order");
}

#[test]
fn stopping() {
    let mut s = Station::new();
    let train = s.put(-900.0, true, &[&ESO]);
    let there = to_signal(s.far_entry);
    s.send(train, &there);
    wait(&mut s, 60.0, |fleet| x(fleet, train) > -500.0);
    let (from, before) = (x(&s, train), s.train(train).speed());
    s.stop(train);
    assert!(s.train(train).speed() == before && !is_done(&s, train), "a cancelled trip does not stop it dead");
    arrive(&mut s, train, 90.0);
    assert!(s.train(train).speed() == 0.0 && x(&s, train) - from > 200.0, "it brakes");
    assert!(s.control().routes().is_empty(), "and then gives up its routes");
    let there = to_signal(s.exit_main);
    assert!(s.send(train, &there).is_valid());
    assert!(arrive(&mut s, train, 90.0) && s.train(train).notice() == ARRIVED, "and can be sent on");

    let there = to_signal(s.block1);
    s.send(train, &there);
    s.advance(3.0);
    assert!(!s.control().routes().is_empty(), "a train on its way holds a route");
    s.remove(train);
    assert!(s.control().routes().is_empty(), "which goes when the train is removed");
}

#[test]
fn edited_track() {
    let mut s = Station::new();
    let train = s.put(-900.0, true, &[&ESO, &WAGON, &WAGON]);
    let there = to_signal(s.exit_main);
    s.send(train, &there);
    wait(&mut s, 60.0, |fleet| x(fleet, train) > -700.0);
    let place = nose(&s, train);
    let is_unmoved = |s: &Station, pieces: usize| {
        let is_there = nose(s, train).distance(place) < 0.05;
        is_there && s.train(train).way().len() == pieces && !is_done(s, train)
    };
    s.signal(place.x - 30.0, 0.0, EAST, SignalType::Distant);
    assert!(is_unmoved(&s, 2), "track may be split under a moving train");
    s.edit(TrackNetwork::undo);
    assert!(is_unmoved(&s, 1), "and joined again");
    s.signal(-200.0, 0.0, EAST, SignalType::Route);
    assert!(
        arrive(&mut s, train, 200.0) && s.train(train).notice() == ARRIVED,
        "a new signal on the way gets its own route"
    );

    let there = to_signal(s.far_entry);
    s.send(train, &there);
    wait(&mut s, 60.0, |fleet| x(fleet, train) > 350.0);
    let gone = s.segment_at(1100.0);
    s.edit(|n| n.remove(&[gone]));
    assert!(s.train(train).trip().is_some_and(|t| t.is_cancelled), "a trip ends when its track is taken away");
    arrive(&mut s, train, 90.0);
    let train = s.train(train);
    assert_eq!((train.notice(), train.speed()), (Some("Cesta k cíli už nevede"), 0.0));
    assert!(x(&s, train.id()) < 1000.0, "the train stops before the gap");
}

/// Puts a locomotive before the exit signal of the loop, facing east.
fn put_on_loop(s: &mut Station, before: f32) -> i32 {
    let place = s.on_loop(before);
    put(s, place, true, &[&ESO])
}

/// Out of a siding with no signal at all, over a switch that lies for the main track.
#[test]
fn without_signals() {
    let mut s = Station::new();
    let siding = s.network().nodes()[&s.exit_loop.node_id].position;
    for id in s.network().signals().keys().copied().collect::<Vec<i32>>() {
        s.edit(|n| n.remove_signal(id));
    }
    let place = s.network().find(siding - vec2(30.0, 0.0), 10.0).expect("there is a loop");
    let train = put(&mut s, place, true, &[&ESO]);
    let end = Destination::joint(s.node_at(1500.0));
    s.send(train, &end);
    s.advance(1.0);
    assert_eq!(s.control().routes().len(), 1, "the way from a siding is locked");
    assert!(arrive(&mut s, train, 200.0) && s.train(train).notice() == ARRIVED, "and the train gets out of it");
    assert!(s.control().routes().is_empty());
}

/// A signal's speed ends beyond the last switch if the next one allows more (D1 articles 52, 113 and 125).
#[test]
fn past_switches() {
    let mut fastest = [0.0_f32; 2];
    for is_exit_clear in [true, false] {
        let mut s = Station::new();
        let entry = s.entry;
        s.change(entry, SignalType::Entry, 40);
        let train = s.put(-900.0, true, &[&ESO]);
        let there = Destination::joint(if is_exit_clear { s.node_at(1500.0) } else { s.exit_main.node_id });
        s.send(train, &there);
        let (mut over, mut beyond) = (0.0_f32, 0.0_f32);
        follow(&mut s, train, 200.0, |fleet| {
            let (x, speed) = (x(fleet, train), speed(fleet.train(train)));
            if x > -599.0 && x < -400.0 {
                over = over.max(speed);
            }
            if x > -250.0 && x < 100.0 {
                beyond = beyond.max(speed);
            }
        });
        assert!(over > 35.0 && over <= 40.5, "40 km/h over the switches ({over})");
        fastest[usize::from(is_exit_clear)] = beyond;
    }
    assert!(fastest[1] > 60.0, "then faster towards a clear exit ({})", fastest[1]);
    assert!(fastest[0] <= 40.5, "but still 40 towards one at stop ({})", fastest[0]);

    // Out of the loop, over the switch at the station's other end.
    let mut s = Station::new();
    let train = put_on_loop(&mut s, 60.0);
    let end = Destination::joint(s.node_at(1500.0));
    s.send(train, &end);
    let (mut slow, mut soon) = (0.0_f32, 0.0_f32);
    follow(&mut s, train, 200.0, |fleet| {
        let (x, speed) = (x(fleet, train), speed(fleet.train(train)));
        if x > 320.0 && x < 410.0 {
            slow = slow.max(speed);
        }
        if x > 500.0 && x < 690.0 {
            soon = soon.max(speed);
        }
    });
    assert!(
        slow > 20.0 && slow <= 40.5 && soon > 50.0,
        "a train speeds up once it is past the last switch ({slow} and {soon} km/h)"
    );
}

/// D1 article 82: no signal is put to stop before a train that could not brake any more.
#[test]
fn protecting() {
    let mut s = Station::new();
    let train = s.put(-950.0, true, &[&ESO]);
    let (entry, far) = (s.entry.id, s.far_entry.id);
    let end = Destination::joint(s.node_at(1500.0));
    s.send(train, &end);
    assert!(wait(&mut s, 5.0, |fleet| fleet.control().route_from(entry).is_some()));
    assert_eq!(s.find_stopping_problem(entry), None, "far from a signal its route may be cancelled");
    wait(&mut s, 60.0, |fleet| x(fleet, train) > -640.0);
    assert!(s.train(train).speed() > 15.0 && s.find_stopping_problem(entry).is_some(), "right before it no more");
    assert_eq!(s.find_stopping_problem(far), None, "a distant signal may still change");
    wait(&mut s, 60.0, |fleet| x(fleet, train) > -500.0);
    assert_eq!(s.find_stopping_problem(entry), None, "nor does a passed one matter");
}

/// A station where the exit signal of the loop only allows shunting, with a locomotive before it.
fn in_siding() -> (Station, i32, TrackSignal) {
    let mut s = Station::new();
    let exit = s.exit_loop;
    s.change(exit, SignalType::Shunting, 0);
    let train = put_on_loop(&mut s, 60.0);
    let shunt = s.now(exit);
    (s, train, shunt)
}

/// A shunting signal is white for shunting until the whole of it has passed (SŽ TNŽ 34 2620, 9.4.1).
#[test]
fn shunting_past_a_shunting_signal() {
    let (mut s, train, shunt) = in_siding();
    s.signal(480.0, 0.0, WEST, SignalType::Entry);
    let there = s.spot(425.0);
    assert!(s.send_as(train, &there, TripKind::Shunting).is_valid());
    let place = s.network().nodes()[&shunt.node_id].position.x;
    let length = s.train(train).length();
    let (mut white_before, mut blue_beside, mut white_behind) = (false, false, false);
    let arrived = follow(&mut s, train, 200.0, |fleet| {
        let past = x(fleet, train) - place;
        let is_white = fleet.control().aspect_of(&shunt).describe() == "Posun dovolen";
        white_before |= is_white && past > -20.0 && past < -1.0;
        // The trip may end, and with it its route, while the train still stands there.
        blue_beside |= !is_white && past > 1.0 && past < length - 1.0 && !is_done(fleet, train);
        white_behind |= is_white && past > length + 1.0;
    });
    assert!(arrived, "the train arrives ({:?})", problem(&s, train));
    assert_eq!(s.train(train).notice(), ARRIVED);
    assert!(white_before, "the shunting signal is white before the train");
    assert!(!blue_beside, "and until the end of the train has passed it");
    assert!(!white_behind && s.shows(shunt) == "Posun zakázán", "it is blue behind the train");
    assert!(s.control().routes().is_empty(), "no route is left");
}

#[test]
fn past_a_shunting_signal_out_of_a_siding() {
    let (mut s, train, shunt) = in_siding();
    assert_eq!(s.shows(shunt), "Posun zakázán", "it is blue while the train has no trip");
    let there = to_signal(s.block1);
    s.send(train, &there);
    check_train_passing(s, train, shunt);
}

/// It is not valid for trains, so it stays blue (SŽ D1, article 220).
fn check_train_passing(mut s: Station, train: i32, shunt: TrackSignal) {
    let mut is_blue = true;
    let arrived = follow(&mut s, train, 200.0, |fleet| {
        is_blue &= fleet.control().aspect_of(&shunt).describe() == "Posun zakázán";
    });
    assert!(arrived && s.train(train).notice() == ARRIVED, "the train arrives ({:?})", problem(&s, train));
    assert!(is_blue, "it is never white for a train");
    assert!(s.control().routes().is_empty(), "no route is left");
}

/// On the way of a route from a main signal, a few segments behind it.
#[test]
fn past_a_shunting_signal_within_a_train_route() {
    let mut s = Station::new();
    s.signal(-500.0, 0.0, EAST, SignalType::Shunting);
    let shunt = s.signal(100.0, 0.0, EAST, SignalType::Shunting);
    let train = s.put(-900.0, true, &[&ESO]);
    let there = to_signal(s.exit_main);
    s.send(train, &there);
    let mut is_blue = true;
    let arrived = follow(&mut s, train, 200.0, |fleet| {
        is_blue &= fleet.control().aspect_of(&shunt).describe() == "Posun zakázán";
    });
    assert!(arrived, "it is not valid for the train, which goes on ({:?})", problem(&s, train));
    assert!(is_blue, "and shunting is never allowed there");
}

#[test]
fn past_a_shunting_signal_along_a_route_set_by_hand() {
    let (mut s, train, shunt) = in_siding();
    let block = s.block1;
    assert!(s.set(shunt, block).is_valid());
    assert_eq!(s.shows(shunt), "Posun dovolen", "a route out of a siding turns its signal white");
    s.send(train, &to_signal(block));
    // It takes over the route when it sets off.
    s.advance(TICK);
    check_train_passing(s, train, shunt);
}

/// Sends the train and tells whether it arrives.
fn goes(s: &mut Station, train: i32, to: f32) -> bool {
    let there = s.spot(to);
    s.send(train, &there).is_valid() && arrive(s, train, 200.0) && s.train(train).notice() == ARRIVED
}

#[track_caller]
fn assert_at(s: &Station, train: i32, place: f32) {
    let x = x(s, train);
    assert!((x - place).abs() < 0.1, "it stands at {x} instead of {place}");
}

#[test]
fn anywhere() {
    let mut s = Station::new();
    let train = s.put(-900.0, true, &[&ESO]);
    let plan = s.plan_trip(train, &s.spot(-700.0));
    assert!(
        plan.is_valid() && (plan.length - (200.0 - 8.4)).abs() < 0.1,
        "a trip can end anywhere ({} m)",
        plan.length
    );
    assert!(goes(&mut s, train, -700.0));
    assert_at(&s, train, -700.0);
    assert!(!s.plan_trip(train, &s.spot(-700.0)).is_valid(), "it stands there already");

    let there = s.spot(-500.0);
    s.send(train, &there);
    s.advance(1.0);
    assert!(s.control().route_from(s.entry.id).is_some_and(|r| r.is_open), "a route may end on open track");
    assert_eq!(s.shows(s.entry), "Opakování návěsti Výstraha", "signalled like one to a signal at stop");
    s.signal(-450.0, 0.0, EAST, SignalType::EtcsLocation);
    assert!(s.train(train).trip().is_some_and(|t| !t.path.is_empty()), "dividing the track there changes nothing");
    assert!(s.control().route_from(s.entry.id).is_some());
    assert!(arrive(&mut s, train, 200.0) && s.control().routes().is_empty(), "it stops at the same place");
    assert_at(&s, train, -500.0);
    assert!(goes(&mut s, train, 249.0), "never nearer than 10 m to a main signal");
    assert_at(&s, train, 240.0);
    assert!(goes(&mut s, train, 850.0), "past signals into the middle of a block");
    assert_at(&s, train, 850.0);
    assert!(goes(&mut s, train, 300.0) && s.train(train).is_reversed(), "and back again");
    assert_at(&s, train, 300.0);
}

#[test]
fn not_quite_anywhere() {
    let mut s = Station::new();
    let train = s.put(-900.0, true, &[&ESO]);
    let is_valid = |s: &Station, x: f32| s.plan_trip(train, &s.spot(x)).is_valid();
    assert!(!is_valid(&s, 399.0) || !is_valid(&s, 385.0), "not where it would be in the way at a switch");
    assert!(is_valid(&s, -430.0), "but before one that branches");
    let there = s.spot(850.0);
    s.send(train, &there);
    wait(&mut s, 60.0, |fleet| x(fleet, train) > -500.0);
    assert!(s.train(train).speed() > 20.0 && !is_valid(&s, x(&s, train) + 50.0), "nor where it cannot brake any more");
    let there = s.spot(600.0);
    assert!(
        s.send(train, &there).is_valid() && arrive(&mut s, train, 90.0),
        "a moving train can get another destination"
    );
    assert_at(&s, train, 600.0);

    // A train standing further on the same track does not matter, one before the place does.
    let mut s = Station::new();
    let train = s.put(-950.0, true, &[&ESO]);
    let other = s.put(-700.0, true, &[&ESO]);
    assert!(goes(&mut s, train, -760.0), "a train beyond the place is not in the way");
    assert_at(&s, train, -760.0);
    let there = s.spot(-650.0);
    s.send(train, &there);
    pass_time(&mut s, 40.0);
    assert!(!is_done(&s, train), "one before it is");
    assert_at(&s, train, -700.0 - 8.4 - 5.0);
    s.remove(other);
    assert!(arrive(&mut s, train, 60.0), "until it is gone");
    assert_at(&s, train, -650.0);
}

const MODERN: PlatformWish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };

#[test]
fn at_platforms() {
    let mut s = Station::new();
    let plan = plan_platform(s.network(), vec2(-100.0, 0.0), vec2(0.0, -3.0), vec2(100.0, -3.0), MODERN);
    let platform = s.edit(|n| n.add_platform(plan.platform.expect("there is room")));
    let notice =
        format!("Stojí u nástupiště {}, {}", platform.number, s.network().stations()[&platform.station_id].name);
    let by = |s: &Station, train: i32, x: f32, z: f32| {
        let point = vec2(x, z);
        Destination::at_platform(s.network(), point, s.network().find(point, 3.0), s.train(train).length())
    };
    let stops_at = |s: &mut Station, train: i32, x: f32, z: f32, expected: f32, what: &str| {
        let there = by(s, train, x, z).expect("there is a platform");
        assert!(s.send(train, &there).is_valid() && arrive(s, train, 200.0), "{what}");
        assert_eq!(s.train(train).notice(), Some(notice.as_str()), "{what}");
        let nose = self::x(s, train);
        assert!((nose - expected).abs() < 0.2, "{what} ({nose})");
    };

    let train = s.put(-900.0, true, &[&ESO, &WAGON]);
    let length = s.train(train).length();
    assert_eq!(
        (by(&s, train, 0.0, 15.0), by(&s, train, -500.0, 0.0)),
        (None, None),
        "no platform is beside other track"
    );
    stops_at(&mut s, train, -80.0, -3.0, -100.0 + length, "a train stops at the near end of a platform");
    stops_at(&mut s, train, 5.0, 0.0, length / 2.0, "in its middle, if the track there is chosen");
    stops_at(&mut s, train, 90.0, -3.0, 100.0, "and at its far end");
    stops_at(&mut s, train, 0.0, -3.0, -length / 2.0, "in the middle also from the other side");

    s.signal(90.0, 0.0, EAST, SignalType::Route);
    let last = s.put(-900.0, true, &[&ESO]);
    s.remove(train);
    stops_at(&mut s, last, 95.0, -3.0, 80.0, "but before a signal that stands there");
    s.remove(last);
    let mut vehicles: Vec<Vehicle> = vec![&WAGON; 10];
    vehicles[0] = &ESO;
    let express = s.put(-850.0, true, &vehicles);
    stops_at(&mut s, express, -90.0, -3.0, 80.0, "a train longer than the platform stops with its front at the end");
}

#[test]
fn at_an_island() {
    let mut pair = TrackNetwork::new();
    for z in [0.0, 10.0] {
        lay(&mut pair, vec2(-200.0, z), vec2(200.0, z));
    }
    let plan = plan_platform(&pair, vec2(-50.0, 0.0), vec2(0.0, 1.0), vec2(50.0, 9.0), MODERN);
    pair.add_platform(plan.platform.expect("there is room"));
    for (z, track) in [(3.0, 0.0), (0.0, 0.0), (7.0, 10.0), (10.0, 10.0)] {
        let point = vec2(0.0, z);
        let there = Destination::at_platform(&pair, point, pair.find(point, 3.0), 40.0).expect("there is a platform");
        assert!((there.stops[0].point.y - track).abs() < 0.01, "an island has two edges");
    }
}
