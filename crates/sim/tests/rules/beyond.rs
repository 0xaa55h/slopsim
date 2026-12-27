//! Trains that come from beyond the map and leave it again.

use crate::single_track::Line;
use crate::station::*;
use sim::math::{Vec2, vec2};
use sim::saves::SavedGame;
use sim::signals::SignalType;
use sim::stations::{LENGTH_BEYOND, LineEnd, add_tunnel, lay_beyond};
use sim::trains::{BPEE, BREJLOVEC_CESKE_DRAHY, Call, Fleet, OPEN_WAGON, Train};

const EDGE: f32 = 2048.0;

/// A single track across the map, with one station in its middle and one beyond each end.
pub struct Through {
    pub fleet: Fleet,
    west: i32,
    middle: i32,
    east: i32,
}

pub fn number_of(fleet: &Fleet, name: &str) -> i32 {
    fleet.control().stations().iter().find(|station| station.shown_name() == name).expect("it is there").id
}

impl Through {
    pub fn new() -> Self {
        let mut fleet = Line::new(1).fleet;
        for side in [-1.0, 1.0] {
            fleet.edit(|n| lay(n, vec2(side * 450.0, 0.0), vec2(side * 2030.0, 0.0)));
        }
        fleet.edit(|n| {
            for (name, side) in [("Západ", -1.0), ("Východ", 1.0)] {
                let end = vec2(side * 2030.0, 0.0);
                lay_beyond(n, &LineEnd { name, ends: &[end], aside: 0.0, after: 0.0 }).expect("the line ends there");
                add_tunnel(n, &[end]).expect("there is track");
            }
        });
        let unnamed = fleet.control().stations().iter().find(|station| station.name.is_none()).expect("one is left").id;
        fleet.name_station(unnamed, "Střed");
        let [west, middle, east] = ["Západ", "Střed", "Východ"].map(|name| number_of(&fleet, name));
        Self { fleet, west, middle, east }
    }

    /// Calls as station, arrival and departure, in minutes after six.
    fn timetable(&mut self, calls: &[(i32, i64, i64)], every: Option<i64>, appears: bool) -> i32 {
        let calls = calls.iter().map(|(station, arrival, departure)| Call {
            station: *station,
            platform: None,
            arrival: 360 + arrival,
            departure: 360 + departure,
            stay: 30,
            engine: None,
        });
        let calls = calls.collect();
        let id = self.fleet.add_timetable();
        self.fleet.change_timetable(id, |t| {
            (t.calls, t.every, t.goes_back) = (calls, every, false);
            if appears {
                t.vehicles = [&BREJLOVEC_CESKE_DRAHY, &BPEE, &BPEE].map(|vehicle| vehicle.icon.to_string()).to_vec();
            }
        });
        assert_eq!(self.fleet.timetables()[&id].find_problem(), None);
        id
    }

    fn until(&mut self, minute: i64) {
        until(&mut self.fleet, minute);
    }
}

/// Lets time pass up to a minute after six.
pub fn until(fleet: &mut Fleet, minute: i64) {
    for _ in 0..((360 + minute) * 60 - fleet.time().seconds()).max(0) * 10 {
        fleet.advance(0.1);
    }
}

fn is_off_the_map(fleet: &Fleet, train: &Train) -> bool {
    fleet.stances_of(train).iter().all(|stance| !fleet.network().map().has(stance.middle(), 0.0))
}

fn states(fleet: &Fleet) -> Vec<String> {
    let state = |train: &Train| {
        let run = train.run().map(|run| (run.timetable, run.turn, run.call, run.arrived, run.problem.clone()));
        format!("{} at {}: {run:?}, {:?}", train.id(), nose(fleet, train.id()), problem(fleet, train.id()))
    };
    fleet.trains().values().map(state).collect()
}

#[test]
fn a_line_goes_on_to_a_station_beyond_the_map() {
    let t = Through::new();
    let network = t.fleet.network();
    let station = t.fleet.control().station(t.east).unwrap();
    assert!(station.is_beyond && !t.fleet.control().station(t.middle).unwrap().is_beyond);
    assert_eq!(station.tracks.len(), 2, "one to come to, one to leave from");
    assert!(station.segments.iter().all(|id| network.segment(*id).fixed), "the player cannot remove it");
    assert_eq!(network.tunnels().len(), 2);
    let tunnel = network.tunnels()[1];
    assert!(tunnel.portal.distance(vec2(EDGE - 40.0, 0.0)) < 0.01 && tunnel.heading.cos() < -0.999, "{tunnel:?}");
    assert!(network.obstacles().iter().any(|hill| hill.contains(vec2(EDGE - 10.0, 5.0))));
    assert!(network.dead_ends().is_empty(), "no buffer stops where nobody sees them");
    let entry = network.signals()[&station.entries[0]];
    assert_eq!(entry.kind, SignalType::Entry);
}

#[test]
fn trains_appear_run_and_vanish() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    t.timetable(&[(west, 0, 10), (middle, 15, 16), (east, 21, 21)], Some(30), true);
    t.until(7);
    assert!(t.fleet.trains().is_empty());
    assert_eq!(t.fleet.until_departure(), Some(60), "time must not be slept through");
    t.until(9);
    assert_eq!(t.fleet.trains().len(), 1, "it appears a little before");
    let train = t.fleet.trains().values().next().unwrap();
    assert!(is_off_the_map(&t.fleet, train) && train.speed() == 0.0);
    let first = train.id();
    let begun = nose(&t.fleet, first);
    t.until(10);
    assert!(nose(&t.fleet, first).distance(begun) < 0.01, "it does not leave early");
    t.until(16);
    let train = t.fleet.train(first);
    assert!(nose(&t.fleet, first).x.abs() < 250.0 && train.speed() == 0.0, "{:?}", states(&t.fleet));
    assert_eq!(t.fleet.delay_of(train), Some(0));
    let gone = wait(&mut t.fleet, 500.0, |fleet| !fleet.trains().contains_key(&first));
    assert!(gone, "{:?}", states(&t.fleet));
    assert!(t.fleet.control().routes().is_empty(), "it leaves no route behind");
    t.until(40);
    assert_eq!(t.fleet.trains().len(), 1, "the next one comes");
}

#[test]
fn all_of_a_train_leaves_the_map_before_it_vanishes() {
    let mut t = Through::new();
    let (west, east) = (t.west, t.east);
    t.timetable(&[(west, 0, 2), (east, 10, 10)], None, true);
    t.until(1);
    let id = *t.fleet.trains().keys().next().unwrap();
    let mut was_out = false;
    for _ in 0..12_000 {
        t.fleet.advance(0.1);
        let Some(train) = t.fleet.trains().get(&id) else { break };
        was_out = is_off_the_map(&t.fleet, train);
    }
    assert!(t.fleet.trains().is_empty() && was_out, "{:?}", states(&t.fleet));
}

#[test]
fn trains_from_both_sides_pass_each_other() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    // Again and again, and with less time than it takes.
    t.timetable(&[(west, 0, 5), (middle, 9, 10), (east, 14, 14)], Some(20), true);
    t.timetable(&[(east, 0, 5), (middle, 9, 10), (west, 14, 14)], Some(20), true);
    t.timetable(&[(east, 0, 9), (west, 16, 16)], Some(20), true);
    let mut seen = 0;
    for minute in 1..=6 * 60 {
        t.until(minute);
        assert!(t.fleet.trains().len() <= 4, "at {minute}: {:?}", states(&t.fleet));
        seen = t.fleet.trains().keys().next_back().copied().unwrap_or(0).max(seen);
    }
    assert!(seen >= 50, "only {seen} trains have come: {:?}", states(&t.fleet));
}

#[test]
fn a_train_turns_round_with_the_next_timetable() {
    let mut t = Through::new();
    let (west, middle) = (t.west, t.middle);
    let back = t.timetable(&[(middle, 0, 20), (west, 26, 26)], None, false);
    let there = t.timetable(&[(west, 0, 5), (middle, 10, 10)], None, true);
    t.fleet.change_timetable(there, |own| own.next = Some(back));
    t.until(18);
    let train = t.fleet.trains().values().next().expect("it waits");
    let run = train.run().expect("it has another one now");
    assert_eq!((run.timetable, run.turn, run.call), (back, 0, 0), "{:?}", states(&t.fleet));
    assert_eq!(t.fleet.departures(middle, 1)[0].train, Some(train.id()));
    t.until(35);
    assert!(t.fleet.trains().is_empty(), "{:?}", states(&t.fleet));
    t.until(24 * 60 + 18);
    assert_eq!(t.fleet.trains().len(), 1, "the same the next day");
}

#[test]
fn both_tracks_of_a_line_go_on() {
    let mut fleet = Line::new(1).fleet;
    let ends = [vec2(2030.0, 300.0), vec2(2032.0, 304.4)];
    fleet.edit(|n| {
        lay(n, vec2(1000.0, 300.0), ends[0]);
        lay(n, vec2(1000.0, 304.4), ends[1]);
        lay_beyond(n, &LineEnd { name: "Dál", ends: &ends, aside: 10.0, after: 0.0 }).expect("the line ends there");
        add_tunnel(n, &ends).expect("there is track");
    });
    let network = fleet.network();
    let station = fleet.control().station(number_of(&fleet, "Dál")).unwrap();
    assert_eq!(station.entries.len(), 2);
    let [come, leave] = [false, true].map(|appear| {
        let tracks = sim::stations::beyond::tracks_beyond(network, station, appear);
        assert_eq!(tracks.len(), 1);
        network.curve(tracks[0][0]).point_at(1.0).y
    });
    assert!(come > leave, "trains keep right: they leave the map on the southern track, {come} and {leave}");
    let tunnel = network.tunnels()[0];
    assert!((tunnel.portal.y - 302.2).abs() < 0.1 && (tunnel.half_width - 5.5).abs() < 0.1, "{tunnel:?}");
    let nowhere = LineEnd { name: "Nikam", ends: &[Vec2::ZERO], aside: 0.0, after: 0.0 };
    assert!(fleet.edit(|n| lay_beyond(n, &nowhere)).is_err());
}

#[test]
fn trains_use_both_tracks_of_a_line() {
    let mut fleet = Line::new(1).fleet;
    fleet.edit(|n| {
        [300.0, 304.4].iter().for_each(|y| lay(n, vec2(-2030.0, *y), vec2(2030.0, *y)));
        for (name, x) in [("Západ", -2030.0), ("Východ", 2030.0)] {
            let ends = [vec2(x, 300.0), vec2(x, 304.4)];
            lay_beyond(n, &LineEnd { name, ends: &ends, aside: 0.0, after: 0.0 }).expect("the line ends there");
        }
    });
    let [west, east] = ["Západ", "Východ"].map(|name| number_of(&fleet, name));
    for (from, to) in [(west, east), (east, west)] {
        let id = fleet.add_timetable();
        let call = |station, minute| Call {
            station,
            platform: None,
            arrival: minute,
            departure: minute,
            stay: 30,
            engine: None,
        };
        fleet.change_timetable(id, |t| {
            (t.calls, t.every, t.goes_back) = (vec![call(from, 365), call(to, 372)], Some(10), false);
            t.vehicles = [&BREJLOVEC_CESKE_DRAHY, &BPEE, &BPEE].map(|vehicle| vehicle.icon.to_string()).to_vec();
        });
    }
    until(&mut fleet, 7);
    assert_eq!(fleet.trains().len(), 2, "one from each side");
    let mut rights = Vec::new();
    for train in fleet.trains().values() {
        let stance = fleet.stances_of(train)[0];
        rights.push(stance.middle().y);
    }
    assert!((rights[0] - rights[1]).abs() > 4.0, "each on its own track: {rights:?}");
    until(&mut fleet, 12);
    assert!(fleet.trains().is_empty(), "{:?}", states(&fleet));
    until(&mut fleet, 60);
    assert!(fleet.trains().len() <= 4, "{:?}", states(&fleet));
}

#[test]
fn a_line_goes_round_another_one() {
    let mut fleet = Line::new(1).fleet;
    let ends = [300.0, 304.5, 309.0, 313.5].map(|y| vec2(2030.0, y));
    fleet.edit(|n| {
        ends.iter().for_each(|end| lay(n, vec2(1000.0, end.y), *end));
        for (name, ends, after) in [("Uvnitř", [ends[1], ends[2]], 0.0), ("Kolem", [ends[0], ends[3]], LENGTH_BEYOND)]
        {
            lay_beyond(n, &LineEnd { name, ends: &ends, aside: 0.0, after }).expect("the line ends there");
        }
        add_tunnel(n, &ends).expect("there is track");
    });
    let network = fleet.network();
    let segments = ["Uvnitř", "Kolem"].map(|name| {
        let station = fleet.control().station(number_of(&fleet, name)).unwrap();
        assert_eq!(station.entries.len(), 2, "{name}");
        station.segments.clone()
    });
    assert!(segments[0].is_disjoint(&segments[1]));
    let end_of = |i: usize| segments[i].iter().map(|id| network.curve(*id).end().x).fold(0.0, f32::max);
    assert!(end_of(0) < EDGE + LENGTH_BEYOND && end_of(1) > EDGE + 2.0 * 700.0, "{} {}", end_of(0), end_of(1));
}

#[test]
fn a_hill_reaches_to_the_edge_everywhere() {
    let mut fleet = Line::new(1).fleet;
    // Two lines that leave the map aslant, 20 m apart.
    let (from, to) = (vec2(1400.0, 1500.0), vec2(1700.0, 2035.0));
    let aside = sim::math::right_of((to - from).to_angle()) * 20.0;
    fleet.edit(|n| {
        lay(n, from, to);
        lay(n, from + aside, to + aside);
        add_tunnel(n, &[to, to + aside]).expect("there is track");
    });
    let tunnel = fleet.network().tunnels()[0];
    for right in [-1.0, 0.0, 1.0].map(|side| side * tunnel.half_width) {
        let foot = tunnel.portal + sim::math::right_of(tunnel.heading) * right;
        let length = tunnel.length + tunnel.slant * right;
        let back = foot - sim::math::direction(tunnel.heading) * length;
        assert!((back.y - EDGE).abs() < 0.1 && length > 39.0, "{back} after {length} m: {tunnel:?}");
    }
}

#[test]
fn all_of_it_is_saved() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    let back = t.timetable(&[(middle, 0, 40), (west, 46, 46)], None, false);
    let there = t.timetable(&[(west, 0, 5), (middle, 11, 11)], None, true);
    t.fleet.change_timetable(there, |own| own.next = Some(back));
    t.timetable(&[(east, 0, 5), (west, 14, 14)], Some(30), true);
    t.until(20);
    let text = SavedGame::of(None, &t.fleet).write();
    let mut again = Fleet::default();
    SavedGame::read(&text).expect("it is whole").play(&mut again);
    assert_eq!(SavedGame::of(None, &again).write(), text);
    assert_eq!(again.network().tunnels(), t.fleet.network().tunnels());
    for fleet in [&mut t.fleet, &mut again] {
        until(fleet, 70);
    }
    assert_eq!(SavedGame::of(None, &again).write(), SavedGame::of(None, &t.fleet).write(), "no train comes twice");
    let broken = text.replace(&format!("[\"{}\"", BREJLOVEC_CESKE_DRAHY.icon), "[\"nothing\"");
    assert!(broken != text && SavedGame::read(&broken).is_err());
}

#[test]
fn a_train_too_long_for_it_is_refused() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    let id = t.timetable(&[(west, 0, 5), (east, 14, 14)], None, true);
    t.fleet.change_timetable(id, |own| own.vehicles.extend(vec![OPEN_WAGON.icon.to_string(); 60]));
    t.until(10);
    assert!(t.fleet.trains().is_empty());
    let table = t.timetable(&[(middle, 0, 15), (east, 20, 20)], None, false);
    assert!(t.fleet.estimate_times(table).is_ok());
}

#[test]
fn it_is_remembered_when_trains_came_and_went() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    let id = t.timetable(&[(west, 0, 10), (middle, 15, 17), (east, 22, 22)], None, true);
    t.until(16);
    let stops = |fleet: &Fleet| -> Vec<_> {
        let passages: Vec<_> = fleet.passages_of(id).collect();
        assert_eq!(passages.len(), 1);
        passages[0].1.iter().map(|stop| (stop.station, stop.arrived, stop.left)).collect()
    };
    let known = stops(&t.fleet);
    assert_eq!(known.len(), 2);
    let left = known[0].2.expect("it has set out");
    assert!((370 * 60..=370 * 60 + 10).contains(&left), "it left at {left}");
    assert!(known[1].1 > left && known[1].1 <= 376 * 60 && known[1].2.is_none(), "{known:?}");

    let mut copy = Fleet::default();
    SavedGame::read(&SavedGame::of(None, &t.fleet).write()).expect("it is whole").play(&mut copy);
    assert_eq!(stops(&copy), known, "it is saved with the game");
    t.until(30);
    assert!(t.fleet.trains().is_empty());
    let known = stops(&t.fleet);
    assert_eq!(known.iter().map(|stop| stop.0).collect::<Vec<_>>(), [west, middle, east], "also of one that is gone");
    assert!(known[1].2.is_some_and(|left| (377 * 60..=377 * 60 + 10).contains(&left)));
    t.fleet.remove_timetable(id);
    assert_eq!(t.fleet.passages_of(id).count(), 0);
}

#[test]
fn lines_have_the_stations_that_trains_run_through() {
    let mut t = Through::new();
    let (west, middle, east) = (t.west, t.middle, t.east);
    // The express does not stop on its way.
    t.timetable(&[(west, 0, 10), (east, 21, 21)], Some(60), true);
    t.timetable(&[(middle, 0, 10), (west, 21, 21)], None, false);
    let lines = t.fleet.served_lines();
    assert_eq!(lines.len(), 1, "the other one is a part of it: {lines:?}");
    let line = &lines[0];
    assert_eq!(line.stations.iter().map(|(station, _)| *station).collect::<Vec<_>>(), [west, middle, east]);
    assert_eq!(line.trains, 25);
    let (half, whole) = (line.place_of(middle).unwrap(), line.place_of(east).unwrap());
    assert!((half / whole - 0.5).abs() < 0.1 && whole > 4000.0, "{line:?}");
}
