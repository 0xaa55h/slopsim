//! Trains that come towards each other on lines with a single track.

use crate::station::*;
use sim::map::Map;
use sim::math::vec2;
use sim::signals::{SignalType, TrackSignal};
use sim::tracks::TrackPosition;
use sim::trains::{Destination, Fleet, Vehicle};

const LONG: f32 = 900.0;

/// Stations on one line from west to east, this far apart. Each has a straight track and a loop on the +Z side.
pub struct Line {
    pub fleet: Fleet,
    pub stations: Vec<f32>,
}

impl Line {
    pub fn new(count: usize) -> Self {
        let stations: Vec<f32> = (0..count).map(|i| (i as f32 - (count - 1) as f32 / 2.0) * 1300.0).collect();
        let mut fleet = Fleet::default();
        let (first, last) = (stations[0], stations[count - 1]);
        if count > 3 {
            fleet.edit(|n| n.set_map(Map { tiles: Map::MOST_TILES, ..Map::default() }));
        }
        fleet.edit(|n| lay(n, vec2(first - 450.0, 0.0), vec2(last + 450.0, 0.0)));
        for x in &stations {
            for (from, to) in
                [((-300.0, 0.0), (-220.0, 15.0)), ((300.0, 0.0), (220.0, 15.0)), ((-220.0, 15.0), (220.0, 15.0))]
            {
                let there = |(dx, z): (f32, f32)| vec2(x + dx, z);
                fleet.edit(|n| lay(n, there(from), there(to)));
            }
        }
        let mut line = Self { fleet, stations };
        for x in line.stations.clone() {
            for (heading, side) in [(EAST, 1.0), (WEST, -1.0)] {
                line.signal(x - side * 400.0, false, heading, SignalType::Entry);
                line.signal(x + side * 180.0, false, heading, SignalType::Exit);
                line.signal(x + side * 180.0, true, heading, SignalType::Exit);
            }
        }
        line
    }

    fn signal(&mut self, x: f32, is_loop: bool, heading: f32, kind: SignalType) -> TrackSignal {
        let at = self.track(x, is_loop);
        let point = self.fleet.network().point_at(at);
        self.fleet.edit(|n| n.place_signal(&n.anchor_at(point, 1.0), heading, kind, 0, false))
    }

    /// The loop is one long bend, 29 to 59 m from the straight track.
    pub fn track(&self, x: f32, is_loop: bool) -> TrackPosition {
        let (z, within) = if is_loop { (45.0, 25.0) } else { (0.0, 1.0) };
        self.fleet.network().find(vec2(x, z), within).expect("there is track")
    }

    pub fn put(&mut self, station: usize, is_loop: bool, east: bool, vehicles: &[Vehicle]) -> i32 {
        let place = self.track(self.stations[station], is_loop);
        put(&mut self.fleet, place, east, vehicles)
    }

    fn send(&mut self, train: i32, station: usize, is_loop: bool) {
        let there = Destination::on_track(self.fleet.network(), self.track(self.stations[station], is_loop));
        let plan = self.fleet.send(train, &there);
        assert!(plan.is_valid(), "{:?}", plan.problem);
    }

    fn all_arrive(&mut self, trains: &[i32]) {
        let arrived = wait(&mut self.fleet, LONG, |fleet| trains.iter().all(|id| is_done(fleet, *id)));
        let waits: Vec<_> = trains.iter().map(|id| (nose(&self.fleet, *id), problem(&self.fleet, *id))).collect();
        assert!(arrived, "they are stuck: {waits:?}");
    }
}

#[test]
fn one_waits_until_the_other_has_left_its_track() {
    // Whichever is sent first, only the eastern one can go first: it stands where the other one wants to go.
    for is_east_first in [true, false] {
        let mut line = Line::new(2);
        let west = line.put(0, false, true, &[&ESO, &WAGON]);
        let east = line.put(1, false, false, &[&ESO, &WAGON]);
        for is_east in [is_east_first, !is_east_first] {
            if is_east {
                line.send(east, 0, true);
            } else {
                line.send(west, 1, false);
            }
        }
        line.all_arrive(&[west, east]);
    }
}

#[test]
fn it_tells_whom_it_waits_for() {
    let mut line = Line::new(2);
    let west = line.put(0, false, true, &[&ESO, &WAGON]);
    let east = line.put(1, false, false, &[&ESO, &WAGON]);
    line.send(east, 0, true);
    line.send(west, 1, false);
    assert!(wait(&mut line.fleet, 60.0, |fleet| problem(fleet, west) == Some("Naproti jede Vlak 2")));
    line.all_arrive(&[west, east]);
}

#[test]
fn trains_pass_each_other_on_the_way() {
    // Each stands where the other one is to go, so they can only change places in the station between.
    let mut line = Line::new(3);
    let west = line.put(0, false, true, &[&ESO, &WAGON]);
    let east = line.put(2, false, false, &[&ESO, &WAGON]);
    line.send(west, 2, false);
    line.send(east, 0, false);
    line.all_arrive(&[west, east]);
}

#[test]
fn two_in_a_row_leave_room_for_the_one_coming() {
    // Were both to go on to the station between, no track there would be left to pass.
    let mut line = Line::new(3);
    let first = line.put(0, false, true, &[&ESO, &WAGON]);
    let second = line.put(0, true, true, &[&ESO, &WAGON]);
    let east = line.put(2, false, false, &[&ESO, &WAGON]);
    line.send(first, 2, false);
    line.send(second, 1, true);
    line.send(east, 0, false);
    line.all_arrive(&[first, second, east]);
}

#[test]
fn those_that_cannot_pass_stay_in_their_stations() {
    // They want to change places, and there is no station between.
    let mut line = Line::new(2);
    let west = line.put(0, false, true, &[&ESO, &WAGON]);
    let east = line.put(1, false, false, &[&ESO, &WAGON]);
    line.send(west, 1, false);
    line.send(east, 0, false);
    pass_time(&mut line.fleet, 200.0);
    let [a, b] = [west, east].map(|id| nose(&line.fleet, id).x);
    assert!(a < line.stations[0] + 180.0 && b > line.stations[1] - 180.0, "{a} and {b}");
    // The player sends one of them elsewhere.
    line.fleet.stop(east);
    line.send(east, 0, true);
    line.all_arrive(&[west, east]);
}

#[test]
fn one_that_is_just_arriving_does_not_count_as_standing_in_the_way() {
    // The third one's end is still on the switch when its trip is nearly over.
    let mut line = Line::new(2);
    let west = line.put(0, true, true, &[&ESO, &WAGON]);
    let east = line.put(1, true, false, &[&ESO, &WAGON]);
    let first = line.put(1, false, false, &[&ESO, &WAGON]);
    line.send(west, 1, true);
    line.send(east, 0, true);
    line.send(first, 0, false);
    pass_time(&mut line.fleet, 200.0);
    assert!(is_done(&line.fleet, first));
    let [a, b] = [west, east].map(|id| nose(&line.fleet, id).x);
    assert!(a < line.stations[0] + 180.0 && b > line.stations[1] - 180.0, "{a} and {b}");
}

#[test]
fn trains_make_room_on_another_track() {
    // The first one may not wait where the one coming towards it wants to end.
    let mut line = Line::new(3);
    let west = line.put(0, false, true, &[&ESO, &WAGON]);
    let east = line.put(2, false, false, &[&ESO, &WAGON]);
    line.send(west, 2, false);
    line.send(east, 1, false);
    line.all_arrive(&[west, east]);
}
