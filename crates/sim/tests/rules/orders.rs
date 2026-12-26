//! Several points one after another: a locomotive goes past a switch and back onto another track.

use crate::station::*;
use sim::signals::SignalType;
use sim::trains::{Destination, Fleet, NextPlan, TripKind, Vehicle};

const SWITCH: f32 = -400.0;

/// The station with an entry signal at its eastern end too, and a train on the main track.
fn station(vehicles: &[Vehicle]) -> (Station, i32) {
    let mut s = Station::new();
    s.signal(480.0, 0.0, WEST, SignalType::Entry);
    let train = s.put(-200.0, false, vehicles);
    (s, train)
}

fn shunt(s: &mut Station, train: i32, x: f32) {
    let there = s.spot(x);
    let plan = s.send_as(train, &there, TripKind::Shunting);
    assert!(plan.is_valid(), "{:?}", plan.problem);
}

/// To the track beside the main one.
fn to_loop(s: &Station) -> Destination {
    Destination::on_track(s.network(), s.on_loop(300.0))
}

fn plan_to_loop(s: &Station, train: i32) -> NextPlan {
    s.plan_next(train, &to_loop(s), Some(TripKind::Shunting))
}

fn add_loop(s: &mut Station, train: i32) {
    let next = plan_to_loop(s, train);
    assert!(s.send_next(train, &next), "{:?}", next.plan.problem);
}

/// The other end of the train than its nose.
fn tail(fleet: &Fleet, id: i32) -> f32 {
    let train = fleet.train(id);
    let stances = fleet.stances_of(train);
    stances.iter().flat_map(|s| [s.front.x, s.rear.x]).fold(f32::MIN, f32::max)
}

/// Lets the train do all it has been told. Returns how far west it stood when it turned round.
fn play(s: &mut Station, train: i32) -> f32 {
    let (mut west, mut turned_at) = (f32::MAX, None);
    let first = s.train(train).is_reversed();
    let done = follow(s, train, 600.0, |fleet| {
        if fleet.train(train).is_reversed() == first {
            west = west.min(nose(fleet, train).x);
        } else if turned_at.is_none() {
            turned_at = Some(west);
        }
    });
    assert!(done, "{:?}", problem(s, train));
    turned_at.expect("it turned round")
}

fn is_on_loop(s: &Station, train: i32) -> bool {
    let there = s.network().point_at(s.on_loop(300.0));
    nose(s, train).distance(there) < 0.5
}

#[test]
fn past_the_switch_and_back_onto_the_other_track() {
    let (mut s, train) = station(&[&ESO]);
    shunt(&mut s, train, -440.0);
    let next = plan_to_loop(&s, train);
    assert!(next.before.is_none() && next.plan.reverses && next.plan.kind == TripKind::Shunting);
    assert!(s.send_next(train, &next));
    assert_eq!(s.train(train).orders().len(), 1);
    let turned = play(&mut s, train);
    assert!((turned + 440.0).abs() < 0.5, "it turned round at {turned}");
    assert!(is_on_loop(&s, train) && s.train(train).orders().is_empty());
    assert_eq!(s.train(train).notice(), Some("V cíli"));
    assert!(s.control().routes().is_empty(), "no route is left");
}

/// By SŽ D1, article 237 (9), all of it has to clear the switch before it turns round.
#[test]
fn the_point_before_is_moved_on_until_the_switch_is_clear() {
    for is_there in [false, true] {
        let (mut s, train) = station(&[&ESO]);
        shunt(&mut s, train, -405.0);
        if is_there {
            assert!(arrive(&mut s, train, 200.0));
            assert!(tail(&s, train) > SWITCH, "it stands on the switch");
        }
        let next = plan_to_loop(&s, train);
        assert!(next.before.is_some() && next.moves_on > 5.0 && next.moves_on < 25.0, "{} m", next.moves_on);
        assert!(s.send_next(train, &next));
        let turned = play(&mut s, train);
        let behind = turned + s.train(train).length();
        assert!(behind < SWITCH && behind > SWITCH - 5.0, "its end was at {behind}");
        assert!(is_on_loop(&s, train));
    }
}

/// The same article: past the signal that lets it back, if it can.
#[test]
fn it_goes_past_the_signal_for_the_way_back() {
    let (mut s, train) = station(&[&ESO]);
    s.signal(-430.0, 0.0, EAST, SignalType::Shunting);
    shunt(&mut s, train, -405.0);
    add_loop(&mut s, train);
    let behind = play(&mut s, train) + s.train(train).length();
    assert!(behind < -430.0 && behind > -435.0, "its end was at {behind}");
    assert!(is_on_loop(&s, train));
}

/// Shunting must not go beyond the limit sign, which is 50 m before the entry signal.
#[test]
fn a_train_too_long_for_the_room_is_refused() {
    let (mut s, train) = station(&[&ESO, &WAGON, &WAGON, &WAGON, &WAGON, &WAGON, &WAGON]);
    shunt(&mut s, train, -450.0);
    let next = plan_to_loop(&s, train);
    assert_eq!(next.plan.problem.as_deref(), Some("Vlak by stál na výhybce a dál nemá kam popojet"));
    assert!(!s.send_next(train, &next));
    assert!(s.train(train).orders().is_empty() && s.train(train).trip().is_some(), "it goes on as it was");
}

#[test]
fn many_points() {
    let (mut s, train) = station(&[&ESO]);
    shunt(&mut s, train, -440.0);
    add_loop(&mut s, train);
    for x in [-440.0, -200.0] {
        let next = s.plan_next(train, &s.spot(x), Some(TripKind::Shunting));
        assert!(s.send_next(train, &next), "{:?}", next.plan.problem);
    }
    assert_eq!(s.train(train).orders().len(), 3);
    let plans = s.plan_orders(train);
    assert!(plans.len() == 3 && plans.iter().all(|plan| plan.is_valid() && plan.reverses));
    assert!(arrive(&mut s, train, 900.0), "{:?}", problem(&s, train));
    let there = nose(&s, train);
    assert!((there.x + 200.0).abs() < 0.5 && there.y.abs() < 0.1, "it stands at {there}");
}

#[test]
fn the_last_point_may_be_wagons() {
    let (mut s, train) = station(&[&ESO]);
    let place = s.on_loop(300.0);
    let wagons = put(&mut s, place, true, &[&WAGON]);
    shunt(&mut s, train, -440.0);
    let next = s.plan_next_coupling(train, wagons);
    assert!(s.send_next(train, &next), "{:?}", next.plan.problem);
    let beyond = s.plan_next(train, &s.spot(-440.0), None);
    assert_eq!(beyond.plan.problem.as_deref(), Some("Po zapřažení už další bod přidat nejde"));
    assert!(wait(&mut s, 400.0, |fleet| fleet.trains().len() == 1), "{:?}", problem(&s, train));
    assert_eq!(s.train(train).cars().len(), 2);
}

#[test]
fn a_new_trip_or_a_stop_forgets_the_points() {
    let (mut s, train) = station(&[&ESO]);
    for stops in [true, false] {
        shunt(&mut s, train, -440.0);
        add_loop(&mut s, train);
        if stops {
            s.stop(train);
        } else {
            shunt(&mut s, train, -300.0);
        }
        assert!(s.train(train).orders().is_empty());
        assert!(arrive(&mut s, train, 200.0) && !is_on_loop(&s, train));
    }
}

#[test]
fn a_point_that_is_gone_ends_it() {
    let (mut s, train) = station(&[&ESO]);
    shunt(&mut s, train, -440.0);
    add_loop(&mut s, train);
    let gone = s.on_loop(300.0).segment_id;
    s.edit(|n| n.remove(&[gone]));
    assert!(arrive(&mut s, train, 300.0));
    assert!((nose(&s, train).x + 440.0).abs() < 0.5, "it got to the first point");
    let notice = s.train(train).notice().unwrap_or_default();
    assert!(notice.starts_with("K dalšímu bodu nejede. "), "{notice:?}");
    assert!(s.train(train).orders().is_empty());
}

/// Without any point before, it is the same as a trip.
#[test]
fn the_first_point_is_a_trip() {
    let (mut s, train) = station(&[&ESO]);
    let there = s.spot(-440.0);
    let next = s.plan_next(train, &there, Some(TripKind::Shunting));
    assert!(next.before.is_none());
    assert_eq!(next.plan, s.plan_trip_as(train, &there, TripKind::Shunting));
    assert!(s.send_next(train, &next) && s.train(train).trip().is_some() && s.train(train).orders().is_empty());
}
