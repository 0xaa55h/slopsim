//! Signals that call trains onto taken track (SŽ D1, article 138).

use crate::station::*;
use sim::signals::{Lamp, SignalType};
use sim::trains::{Destination, Fleet};

const STOP: &str = "Stůj";
const CALL_ON: &str = "Přivolávací návěst";

fn may_call_on(fleet: &Fleet, train: i32) -> bool {
    fleet.train(train).trip().is_some_and(|t| t.may_call_on())
}

#[test]
fn by_hand() {
    let mut s = Station::new();
    let distant = s.signal(-990.0, 0.0, EAST, SignalType::Block);
    s.occupy(s.segment_at(0.0), true);
    s.occupy(s.on_loop(60.0).segment_id, true);
    assert!(!s.set(s.entry, s.exit_main).is_valid(), "taken track refuses a normal route");
    let (entry, exit) = (s.entry, s.exit_main.node_id);
    let made = s.control_mut().set_route(entry.id, exit, true).routes;
    assert!(made.len() == 1 && made[0].is_call_on, "but a train can be called on");
    assert_eq!(s.shows(entry), CALL_ON);
    let aspect = s.control().aspect_of(&entry);
    assert_eq!((aspect.red, aspect.white), (Lamp::On, Lamp::Slow), "red stays, white flashes");
    assert_eq!((aspect.upper_yellow, aspect.lower_yellow), (Lamp::Off, Lamp::Off));
    assert!(!s.control().may_pass(&entry));
    assert!(
        s.shows(distant).contains("Výstraha"),
        "the signal before still tells to expect stop: {}",
        s.shows(distant)
    );
    let route = s.control().route_from(entry.id).expect("it is set");
    assert_eq!(s.control().speed_of(route), 40, "40 km/h at most");
    let id = route.id;
    s.control_mut().cancel(id);
    assert_eq!(s.shows(entry), STOP, "without the route it is at stop again");

    s.change(entry, SignalType::EtcsStop, 0);
    s.control_mut().set_route(entry.id, exit, true);
    let aspect = s.control().aspect_of(&s.now(entry));
    assert_eq!(
        (aspect.white, aspect.blue, aspect.red),
        (Lamp::Slow, Lamp::Off, Lamp::Off),
        "an ETCS marker shows only the white light"
    );
}

#[test]
fn when_it_is_not_needed() {
    let mut s = Station::new();
    let (entry, main, on_loop) = (s.entry.id, s.exit_main.node_id, s.exit_loop.node_id);
    let made = s.control_mut().set_route(entry, main, true).routes;
    assert!(made.len() == 1 && !made[0].is_call_on, "free track needs none, even if it is asked for");
    assert!(
        !s.control_mut().set_route(entry, on_loop, true).is_valid(),
        "a route that is set already is never crossed"
    );
    let mut s = Station::new();
    s.occupy(s.segment_at(-500.0), true);
    assert!(!s.control_mut().set_route(entry, main, true).is_valid(), "nor vehicles before a switch");
}

#[test]
fn on_a_trip() {
    let mut s = Station::new();
    let wagons = s.put(100.0, true, &[&WAGON, &WAGON]);
    let place = s.on_loop(60.0);
    s.place(place, true, &[&WAGON]).expect("there is room");
    let train = s.put(-900.0, true, &[&ESO]);
    let (entry, there) = (s.entry, Destination::joint(s.exit_main.node_id));
    assert!(s.send(train, &there).is_valid(), "a trip to taken track can be planned");
    wait(&mut s, 90.0, |fleet| fleet.train(train).speed() == 0.0 && fleet.train(train).driven() > 100.0);
    assert_eq!((problem(&s, train), s.shows(entry).as_str()), (Some("Kolej je obsazená"), STOP), "the train waits");
    assert!(may_call_on(&s, train), "and may be called on");
    pass_time(&mut s, 10.0);
    assert!(s.train(train).speed() == 0.0 && s.shows(entry) == STOP, "that never happens by itself");

    s.call_on(train);
    let mut fastest = 0.0_f32;
    let mut has_shown = false;
    assert!(follow(&mut s, train, 200.0, |fleet| {
        fastest = fastest.max(speed(fleet.train(train)));
        has_shown |= fleet.control().aspect_of(&entry).describe() == CALL_ON;
    }));
    assert!(has_shown && fastest > 35.0 && fastest < 40.1, "it goes on at no more than 40 km/h: {fastest}");
    let last = s.stances_of(s.train(wagons))[1].middle().x - WAGON.length / 2.0;
    let gap = last - nose(&s, train).x;
    assert!(gap > 4.0 && gap < 6.0, "and stops {gap} m before what stands there");
    assert_eq!(s.train(train).notice(), Some("Dojel ke stojícím vozům"));
    assert!(s.control().routes().is_empty() && !may_call_on(&s, train), "nothing stays locked");
    let coupling = s.plan_coupling(train, wagons);
    assert!(coupling.is_valid() && s.send(train, &coupling.destination).is_valid());
    assert!(arrive(&mut s, train, 30.0) && s.train(train).cars().len() == 3, "then it can be coupled");
}

/// Beyond the next main signal it goes as fast as ever.
#[test]
fn onward() {
    let mut s = Station::new();
    let straight = s.segment_at(200.0);
    s.control_mut().mark_occupied(&[straight], true);
    let train = s.put(-900.0, true, &[&ESO]);
    s.occupy(s.on_loop(60.0).segment_id, true);
    let there = Destination::joint(s.block2.node_id);
    s.send(train, &there);
    wait(&mut s, 90.0, |fleet| fleet.train(train).speed() == 0.0 && fleet.train(train).driven() > 100.0);
    s.call_on(train);
    pass_time(&mut s, 5.0);
    s.control_mut().mark_occupied(&[straight], false);
    let (mut inside, mut beyond) = (0.0_f32, 0.0_f32);
    assert!(follow(&mut s, train, 300.0, |fleet| {
        let (x, speed) = (nose(fleet, train).x, speed(fleet.train(train)));
        if x > -600.0 && x < 250.0 {
            inside = inside.max(speed);
        } else if x > 300.0 {
            beyond = beyond.max(speed);
        }
    }));
    assert!(inside < 40.1 && beyond > 60.0, "on sight only up to the next main signal: {inside}, then {beyond} km/h");
}
