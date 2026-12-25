//! How trains slow down, and where they stop.

use crate::station::*;
use sim::math::vec2;
use sim::saves::SavedGame;
use sim::signals::SignalType;
use sim::trains::{BPEE, BREJLOVEC_CESKE_DRAHY, Destination, Fleet, OPEN_WAGON, ORCHESTRION, Vehicle};

const FREIGHT: [Vehicle; 4] = [&BREJLOVEC_CESKE_DRAHY, &OPEN_WAGON, &OPEN_WAGON, &OPEN_WAGON];
const COACHES: [Vehicle; 4] = [&BREJLOVEC_CESKE_DRAHY, &BPEE, &BPEE, &BPEE];

/// How a train went to the exit signal: its speed and place in every moment, in m/s and metres.
fn drive(vehicles: &[Vehicle]) -> (Vec<(f32, f32)>, f32) {
    let mut s = Station::new();
    let train = s.put(-850.0, true, vehicles);
    let there = Destination::joint(s.exit_main.node_id);
    assert!(s.send(train, &there).is_valid());
    let mut moments = Vec::new();
    let look = |fleet: &Fleet| moments.push((fleet.train(train).speed(), nose(fleet, train).x));
    assert!(follow(&mut s, train, 200.0, look));
    let at = nose(&s, train).x;
    (moments, at)
}

/// Metres from a speed in m/s until it stands.
fn distance_from(speed: f32, (moments, at): &(Vec<(f32, f32)>, f32)) -> f32 {
    let last = moments.iter().rposition(|moment| moment.0 >= speed).expect("it gets that fast");
    at - moments[last].1
}

#[test]
fn heavier_wagons_need_longer() {
    let [railcar, coaches, freight] = [&[&ORCHESTRION][..], &COACHES, &FREIGHT].map(|v| distance_from(15.0, &drive(v)));
    assert!(railcar < coaches && coaches < freight, "{railcar}, {coaches} and {freight} m");
    assert!((130.0..160.0).contains(&railcar) && (200.0..290.0).contains(&freight), "{railcar} and {freight} m");
}

#[test]
fn brakes_bite_little_by_little_and_hold_to_the_end() {
    for vehicles in [&[&ORCHESTRION][..], &COACHES, &FREIGHT] {
        let (moments, at) = drive(vehicles);
        assert!((at - 240.0).abs() < 0.1, "it stops 10 m before a main signal ({at})");
        let speeds: Vec<f32> = moments.iter().map(|moment| moment.0).collect();
        let slowed: Vec<f32> = speeds.windows(2).map(|pair| (pair[0] - pair[1]) / TICK).collect();
        let last = speeds.iter().rposition(|speed| *speed > 0.1).expect("it goes");
        // Where it stops, brakes let go at once.
        let rises = slowed[..last].windows(2).map(|pair| pair[1].max(0.0) - pair[0].max(0.0));
        let steepest = rises.fold(0.0, f32::max);
        assert!(steepest < 0.05, "by {steepest} m/s² in a moment");
        assert!((0.3..0.9).contains(&slowed[last - 3]), "it still brakes when it stops ({})", slowed[last - 3]);
    }
}

#[test]
fn freight_trains_are_not_fast() {
    let mut s = Station::new();
    let train = s.put(-850.0, true, &[&ESO, &OPEN_WAGON]);
    assert_eq!(s.train(train).top_speed(), 100);
    let coaches = s.put(100.0, true, &[&ESO, &BPEE]);
    assert_eq!(s.train(coaches).top_speed(), 140);
}

/// SŽ D1 lets a train go closer than 10 m to a main signal if it is too long for that.
#[test]
fn closer_if_the_end_would_stay_on_a_switch() {
    let stops_at = |place: f32| {
        let mut s = Station::new();
        s.lay(-150.0, 0.0, -230.0, 15.0);
        let signal = s.signal(place, 0.0, EAST, SignalType::Route);
        let train = s.put(-500.0, true, &[&ESO, &WAGON]);
        let there = Destination::joint(signal.node_id);
        assert!(s.send(train, &there).is_valid() && arrive(&mut s, train, 200.0));
        (place - nose(&s, train).x, s.train(train).length())
    };
    let (usual, length) = stops_at(50.0);
    assert!((usual - 10.0).abs() < 0.1, "{usual} m");
    let (closer, _) = stops_at(-150.0 + length + 7.0);
    assert!((closer - 7.0).abs() < 0.1, "{closer} m");
    let (closest, _) = stops_at(-150.0 + length + 2.0);
    assert!((closest - 5.0).abs() < 0.1, "{closest} m");
}

/// Trains in games saved when they stopped 5 m before signals.
#[test]
fn one_that_stands_too_close_goes_on() {
    let mut s = Station::new();
    let train = s.put(245.0 - 8.4, true, &[&ESO]);
    assert!(!s.plan_trip(train, &Destination::joint(s.exit_main.node_id)).is_valid(), "it is there");
    let on = s.spot(600.0);
    assert!(s.send(train, &on).is_valid() && arrive(&mut s, train, 100.0));
}

#[test]
fn braking_goes_on_after_loading() {
    let mut s = Station::new();
    let train = s.put(-850.0, true, &FREIGHT);
    let there = Destination::joint(s.exit_main.node_id);
    s.send(train, &there);
    let mut fastest = 0.0_f32;
    let is_braking = |fleet: &Fleet| {
        fastest = fastest.max(fleet.train(train).speed());
        fleet.train(train).speed() < fastest - 0.3
    };
    assert!(wait(&mut s, 200.0, is_braking));
    let mut copy = Fleet::default();
    SavedGame::read(&SavedGame::of(1, None, &s).write()).expect("it is whole").play(&mut copy);
    for _ in 0..2700 {
        s.advance(TICK);
        copy.advance(TICK);
        assert!(nose(&s, train).distance(nose(&copy, train)) < 0.01);
    }
    assert!(is_done(&copy, train) && nose(&copy, train).distance(vec2(240.0, 0.0)) < 0.1);
}
