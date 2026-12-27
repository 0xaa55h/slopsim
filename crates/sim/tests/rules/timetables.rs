//! Trains that run by timetables.

use crate::single_track::Line;
use crate::station::*;
use sim::math::vec2;
use sim::saves::SavedGame;
use sim::stations::{PlatformWish, StationStyle, plan_platform};
use sim::trains::{BPEE, Call, Fleet, GameTime, KOCOUR, OPEN_WAGON, TripKind, Vehicle};

const LOCAL: [Vehicle; 2] = [&ESO, &WAGON];

/// Named stations on a single track, each with platform 1 at the straight track and platform 2 at the loop.
struct Railway {
    line: Line,
    /// Their numbers, from west to east.
    stations: Vec<i32>,
}

impl Railway {
    fn new(count: usize) -> Self {
        let mut line = Line::new(count);
        let mut stations = Vec::new();
        for x in line.stations.clone() {
            for is_loop in [false, true] {
                let network = line.fleet.network();
                let [from, to] = [-90.0, 90.0].map(|dx| network.point_at(line.track(x + dx, is_loop)));
                let wish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };
                let side = if is_loop { 1.0 } else { -1.0 };
                let plan = plan_platform(network, from, vec2(0.0, side), to, wish);
                assert_eq!(plan.problem, None);
                let platform = line.fleet.edit(|n| n.add_platform(plan.platform.expect("it is valid")));
                if !is_loop {
                    stations.push(platform.station_id);
                }
            }
        }
        Self { line, stations }
    }

    fn fleet(&mut self) -> &mut Fleet {
        &mut self.line.fleet
    }

    /// Calls as station, arrival and departure, in minutes after six.
    fn timetable(&mut self, calls: &[(usize, i64, i64)], every: Option<i64>, goes_back: bool) -> i32 {
        let calls = calls.iter().map(|(station, arrival, departure)| Call {
            station: self.stations[*station],
            platform: None,
            arrival: 360 + arrival,
            departure: 360 + departure,
            stay: 30,
            engine: None,
        });
        let calls = calls.collect();
        let id = self.fleet().add_timetable();
        self.fleet().change_timetable(id, |t| (t.calls, t.every, t.goes_back) = (calls, every, goes_back));
        assert_eq!(self.line.fleet.timetables()[&id].find_problem(), None);
        id
    }

    fn train(&mut self, station: usize, is_loop: bool, timetable: i32) -> i32 {
        let train = self.line.put(station, is_loop, true, &LOCAL);
        self.fleet().give_timetable(train, Some(timetable));
        train
    }

    /// Lets time pass up to a minute after six.
    fn until(&mut self, minute: i64) {
        let left = (360 + minute) * 60 - self.line.fleet.time().seconds();
        assert!(left >= 0, "it is {} already", self.line.fleet.time());
        for _ in 0..left * 10 {
            self.line.fleet.advance(0.1);
        }
    }

    fn is_at(&self, train: i32, station: usize) -> bool {
        let train = self.line.fleet.train(train);
        let place = nose(&self.line.fleet, train.id());
        train.speed() == 0.0 && (place.x - self.line.stations[station]).abs() < 100.0
    }

    fn state(&self, train: i32) -> String {
        let fleet = &self.line.fleet;
        let known = fleet.train(train);
        let run = known.run().map(|run| (run.turn, run.call, run.arrived, run.late, run.problem.clone()));
        format!("{} at {}: {run:?}, {:?}", fleet.time(), nose(fleet, train), problem(fleet, train))
    }
}

#[test]
fn a_timetable_has_to_make_sense() {
    let mut r = Railway::new(2);
    let id = r.fleet().add_timetable();
    let mut table = r.fleet().timetables()[&id].clone();
    assert!(table.find_problem().is_some(), "it is empty");
    let [a, b] = [r.stations[0], r.stations[1]];
    let call =
        |station, arrival, departure| Call { station, platform: None, arrival, departure, stay: 30, engine: None };
    let mut judge = |calls: &[Call]| {
        table.calls = calls.to_vec();
        table.find_problem().map(|(i, _)| i)
    };
    assert_eq!(judge(&[call(a, 0, 10), call(b, 15, 20)]), None);
    assert_eq!(judge(&[call(a, 0, 10), call(b, 9, 20)]), Some(1), "it cannot arrive before it leaves");
    assert_eq!(judge(&[call(a, 0, 10), call(b, 15, 14)]), Some(1), "nor leave before it arrives");
    assert_eq!(judge(&[call(a, 0, 10), call(a, 15, 20)]), Some(1), "nor go to where it is");

    table.calls = vec![call(a, 0, 10), call(b, 15, 20), call(a, 26, 30)];
    let times: Vec<_> = table.turn().iter().map(|call| (call.arrival, call.departure)).collect();
    assert_eq!(times, [(10, 10), (15, 20), (26, 30), (36, 41), (46, 46)], "it takes as long back");
    table.every = Some(20);
    assert_eq!(table.trains_needed(), 2);
}

#[test]
fn it_never_leaves_early() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 2), (1, 4, 7), (2, 9, 12)], None, false);
    let train = r.train(0, false, id);
    let begun = nose(&r.line.fleet, train);
    r.until(2);
    assert!(nose(&r.line.fleet, train).distance(begun) < 0.01);
    pass_time(r.fleet(), 10.0);
    assert!(r.line.fleet.train(train).speed() > 0.0, "{}", r.state(train));
    r.until(6);
    assert!(r.is_at(train, 1), "{}", r.state(train));
    assert_eq!(r.line.fleet.delay_of(r.line.fleet.train(train)), Some(0));
    r.until(7);
    assert!(r.is_at(train, 1), "{}", r.state(train));
    r.until(11);
    assert!(r.is_at(train, 2), "{}", r.state(train));
}

#[test]
fn a_late_train_stays_only_as_long_as_it_has_to() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 1), (1, 3, 8), (2, 10, 12)], None, false);
    let train = r.train(0, false, id);
    let segment = r.line.track(r.line.stations[0] + 500.0, false).segment_id;
    r.fleet().control_mut().mark_occupied(&[segment], true);
    r.until(8);
    let delay = |r: &Railway| r.line.fleet.delay_of(r.line.fleet.train(train)).unwrap() / 60;
    assert_eq!(delay(&r), 5, "it is overdue: {}", r.state(train));
    r.fleet().control_mut().mark_occupied(&[segment], false);
    assert!(wait(r.fleet(), 300.0, |fleet| fleet.train(train).run().unwrap().arrived.is_some()));
    assert!(r.is_at(train, 1) && delay(&r) >= 6, "{}", r.state(train));
    let since = r.line.fleet.time().seconds();
    assert!(wait(r.fleet(), 100.0, |fleet| fleet.train(train).speed() > 0.0));
    let stayed = r.line.fleet.time().seconds() - since;
    assert!((29..40).contains(&stayed), "{stayed} s");
    assert!((1..=3).contains(&delay(&r)), "a long stay makes up for some of it: {}", r.state(train));
}

#[test]
fn it_goes_back_empty_in_time() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 2), (1, 5, 6), (2, 9, 11)], Some(60), false);
    let train = r.train(0, false, id);
    r.until(40);
    assert!(r.is_at(train, 2), "it waits where it has come to: {}", r.state(train));
    r.until(61);
    assert!(r.is_at(train, 0), "{}", r.state(train));
    r.until(70);
    assert!(r.is_at(train, 2), "{}", r.state(train));
}

#[test]
fn it_goes_back_the_same_way_over_and_over() {
    let mut r = Railway::new(3);
    // Back in the first station at 6:19.
    let id = r.timetable(&[(0, 0, 1), (1, 4, 5), (2, 8, 12)], Some(20), true);
    let train = r.train(0, true, id);
    for turn in 0..4 {
        r.until(20 * turn + 11);
        assert!(r.is_at(train, 2), "turn {turn}: {}", r.state(train));
        r.until(20 * turn + 21);
        assert!(r.is_at(train, 0), "turn {turn}: {}", r.state(train));
        assert_eq!(r.line.fleet.delay_of(r.line.fleet.train(train)), Some(0));
    }
}

#[test]
fn midnight_does_not_matter() {
    let mut r = Railway::new(2);
    let id = r.timetable(&[(0, 0, 0), (1, 3, 3)], None, true);
    r.fleet().change_timetable(id, |t| {
        (t.calls[0].departure, t.calls[1].arrival, t.calls[1].departure) = (24 * 60 - 1, 24 * 60 + 2, 24 * 60 + 5);
    });
    r.fleet().set_time(GameTime::at((24 * 60 - 3) * 60));
    let train = r.train(0, false, id);
    r.until(18 * 60 + 4);
    assert!(r.is_at(train, 1), "{}", r.state(train));
    r.until(18 * 60 + 9);
    assert!(r.is_at(train, 0), "{}", r.state(train));
    assert_eq!(r.line.fleet.time().day(), 2);
    assert_eq!(r.line.fleet.delay_of(r.line.fleet.train(train)), Some(0));
    let next = r.line.fleet.departures(r.stations[0], 1)[0];
    assert_eq!((next.minute, next.train), (2 * 24 * 60 - 1, Some(train)), "the next evening");
}

#[test]
fn what_the_player_says_goes_first() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 2), (1, 5, 8), (2, 11, 13)], None, false);
    let train = r.train(0, false, id);
    let there = sim::trains::Destination::on_track(r.line.fleet.network(), r.line.track(r.line.stations[1], true));
    assert!(r.fleet().send_as(train, &there, TripKind::Train).is_valid());
    r.until(6);
    assert!(r.is_at(train, 1) && r.line.fleet.train(train).run().unwrap().is_aside, "{}", r.state(train));
    r.until(10);
    assert!(r.is_at(train, 1), "it stays where it was sent: {}", r.state(train));
    r.fleet().resume_timetable(train);
    r.until(16);
    assert!(r.is_at(train, 2), "and goes on by its timetable when told: {}", r.state(train));
}

#[test]
fn any_platform_is_a_free_one() {
    for is_loop_taken in [false, true] {
        let mut r = Railway::new(2);
        let id = r.timetable(&[(0, 0, 1), (1, 4, 5)], None, false);
        let train = r.train(0, false, id);
        r.line.put(1, is_loop_taken, true, &[&WAGON]);
        r.until(5);
        assert!(r.is_at(train, 1), "{}", r.state(train));
        let expected = if is_loop_taken { 1 } else { 2 };
        let number = r.line.fleet.train(train).notice().unwrap().to_owned();
        assert!(number.contains(&format!("nástupiště {expected}")), "{number}");
    }
    // One that is asked for is waited for.
    let mut r = Railway::new(2);
    let id = r.timetable(&[(0, 0, 1), (1, 4, 5)], None, false);
    r.fleet().change_timetable(id, |t| t.calls[1].platform = Some(1));
    let train = r.train(0, false, id);
    let wagon = r.line.put(1, false, true, &[&WAGON]);
    r.until(6);
    assert!(!r.is_at(train, 1), "{}", r.state(train));
    r.fleet().remove(wagon);
    r.until(9);
    assert!(r.is_at(train, 1), "{}", r.state(train));
}

/// A train that waits for its time on the only free track is not there for good.
#[test]
fn trains_that_meet_wait_for_each_other() {
    let mut r = Railway::new(4);
    let id = r.timetable(&[(0, 0, 1), (1, 4, 5), (2, 8, 9), (3, 12, 15)], Some(30), true);
    // The other way round, at the same times.
    let other = r.timetable(&[(3, 0, 1), (2, 4, 5), (1, 8, 9), (0, 12, 15)], Some(30), true);
    let trains = [r.train(0, false, id), r.train(3, false, other)];
    for half in 1..=8 {
        r.until(half * 15);
        for train in trains {
            let delay = r.line.fleet.delay_of(r.line.fleet.train(train)).unwrap();
            assert!(delay < 10 * 60, "{}", r.state(train));
        }
    }
    assert!(trains.iter().all(|train| r.line.fleet.train(*train).run().unwrap().turn >= 3));
}

#[test]
fn trains_of_one_timetable_take_turns() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 5), (1, 9, 10), (2, 14, 18)], Some(20), true);
    assert_eq!(r.line.fleet.timetables()[&id].trains_needed(), 2);
    let trains = [r.train(0, false, id), r.train(0, true, id)];
    let turns = |r: &Railway| trains.map(|train| r.line.fleet.train(train).run().unwrap().turn);
    assert_eq!(turns(&r), [0, 1]);
    assert_eq!(r.line.fleet.name_of(r.line.fleet.train(trains[1])), "Os 1");
    let mut seen = Vec::new();
    for minute in 1..=100 {
        r.until(minute);
        assert_ne!(turns(&r)[0], turns(&r)[1]);
        seen.extend(turns(&r));
    }
    assert!((0..=4).all(|turn| seen.contains(&turn)), "none is left out");
}

#[test]
fn stations_know_who_leaves_next() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 5), (1, 9, 10), (2, 14, 18)], Some(40), true);
    let train = r.train(0, false, id);
    let [first, middle, last] = [r.stations[0], r.stations[1], r.stations[2]];
    let shown = |r: &Railway, station| -> Vec<_> {
        r.line.fleet.departures(station, 3).iter().map(|d| (d.minute - 360, d.to, d.train)).collect()
    };
    assert_eq!(shown(&r, middle), [(10, last, Some(train)), (23, first, Some(train)), (50, last, None)]);
    let next = r.line.fleet.departures(first, 1)[0];
    assert_eq!((next.minute, next.platform, next.delay), (365, Some(1), 0));
    r.until(12);
    assert_eq!(shown(&r, middle)[0], (23, first, Some(train)), "that one has left");
}

#[test]
fn times_can_be_filled_in() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 5), (1, 100, 101), (2, 200, 204)], None, true);
    let train = r.train(0, false, id);
    let calls = r.line.fleet.estimate_times(id).expect("there is a way");
    r.fleet().change_timetable(id, |t| t.calls = calls.clone());
    assert_eq!(r.line.fleet.timetables()[&id].find_problem(), None);
    assert_eq!(
        (calls[1].departure - calls[1].arrival, calls[2].departure - calls[2].arrival),
        (1, 4),
        "stays are kept"
    );
    for (i, call) in calls.iter().enumerate().skip(1) {
        r.until(call.arrival - 360);
        assert!(r.is_at(train, i), "it is there in time: {}", r.state(train));
        let arrived = r.line.fleet.train(train).run().unwrap().arrived.unwrap();
        assert!(call.arrival * 60 - arrived < 120, "and does not wait long: {arrived}");
    }
}

#[test]
fn freight_trains_need_no_platform() {
    let mut r = Railway::new(2);
    let id = r.timetable(&[(0, 0, 1), (1, 6, 10)], None, true);
    let train = r.line.put(0, true, true, &[&KOCOUR, &OPEN_WAGON, &OPEN_WAGON]);
    r.fleet().give_timetable(train, Some(id));
    r.until(7);
    let there = nose(&r.line.fleet, train).x - r.line.stations[1];
    assert!(there.abs() < 300.0 && r.line.fleet.train(train).speed() == 0.0, "{}", r.state(train));
    r.until(20);
    assert_eq!(r.line.fleet.train(train).run().unwrap().turn, 1, "{}", r.state(train));
}

#[test]
fn it_says_why_it_cannot_go() {
    let mut r = Railway::new(2);
    let id = r.timetable(&[(0, 0, 1), (1, 4, 5)], None, false);
    let train = r.train(0, false, id);
    let gone = r.line.track(0.0, false).segment_id;
    r.fleet().edit(|n| n.remove(&[gone]));
    r.until(2);
    let why = |r: &Railway| r.line.fleet.train(train).run().unwrap().problem.clone().unwrap_or_default();
    assert!(why(&r).starts_with("Do stanice"), "{}", r.state(train));
    r.fleet().change_timetable(id, |t| t.calls[1].station = 9999);
    r.until(5);
    r.fleet().change_timetable(id, |t| t.calls.clear());
    r.until(6);
    assert_eq!(why(&r), "Přidej aspoň dvě stanice");
    assert!(r.line.fleet.delay_of(r.line.fleet.train(train)).is_some());
    r.fleet().remove_timetable(id);
    assert!(r.line.fleet.train(train).run().is_none());
    assert_eq!(r.line.fleet.name_of(r.line.fleet.train(train)), format!("Vlak {train}"));
}

#[test]
fn saved_games_remember_timetables() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 1), (1, 4, 5), (2, 8, 12)], Some(20), true);
    // Only real vehicles are known when the game is loaded.
    let train = r.line.put(0, true, true, &[&KOCOUR, &BPEE]);
    r.fleet().give_timetable(train, Some(id));
    // In a station, on the way, and at the end.
    for minute in [0, 2, 4, 9, 14] {
        r.until(minute);
        let mut other = Fleet::default();
        SavedGame::read(&SavedGame::of(None, &r.line.fleet).write()).expect("it is whole").play(&mut other);
        assert_eq!(other.timetables(), r.line.fleet.timetables());
        for _ in 0..12 * 600 {
            other.advance(0.1);
        }
        let (mut here, mut there) = (Railway::new(3), other.train(train).run().unwrap().clone());
        here.line.fleet = Fleet::default();
        SavedGame::read(&SavedGame::of(None, &r.line.fleet).write()).expect("it is whole").play(&mut here.line.fleet);
        here.until(minute + 12);
        let known = here.line.fleet.train(train).run().unwrap();
        (there.problem, there.late) = (known.problem.clone(), known.late);
        assert_eq!((there.turn, there.call), (known.turn, known.call));
        assert_eq!(here.line.fleet.delay_of(here.line.fleet.train(train)), Some(0), "{}", here.state(train));
    }
}

/// Times of a timetable: arrival and departure of every call.
fn times(r: &Railway, id: i32) -> Vec<(i64, i64)> {
    r.line.fleet.timetables()[&id].calls.iter().map(|call| (call.arrival, call.departure)).collect()
}

#[test]
fn what_follows_moves_with_a_changed_time() {
    let mut r = Railway::new(3);
    let id = r.timetable(&[(0, 0, 0), (1, 5, 7), (2, 12, 14)], None, false);
    let before = times(&r, id);
    let begin = before[0].1;
    r.line.fleet.change_timetable(id, |t| t.set_departure(1, begin + 10));
    assert_eq!(times(&r, id)[1..], [(begin + 5, begin + 10), (begin + 15, begin + 17)]);
    r.line.fleet.change_timetable(id, |t| t.set_arrival(1, begin + 3));
    assert_eq!(times(&r, id)[1..], [(begin + 3, begin + 8), (begin + 13, begin + 15)]);
    // Ten minutes to midnight. What comes after it is on the next day.
    r.line.fleet.change_timetable(id, |t| t.set_departure(0, 23 * 60 + 50));
    assert_eq!(times(&r, id)[2], (24 * 60 + 3, 24 * 60 + 5));
    r.line.fleet.change_timetable(id, |t| t.set_arrival(2, 23 * 60 + 59));
    assert_eq!(times(&r, id)[2], (23 * 60 + 59, 24 * 60 + 1));
    r.line.fleet.change_timetable(id, |t| t.move_up(2));
    let timetable = &r.line.fleet.timetables()[&id];
    assert_eq!(timetable.calls[1].arrival, 23 * 60 + 53);
    assert_eq!(timetable.find_problem(), None);
}

#[test]
fn stations_can_be_added_one_after_another() {
    let mut r = Railway::new(3);
    let stations: Vec<i32> = r.line.fleet.network().stations().keys().copied().collect();
    let id = r.line.fleet.add_timetable();
    assert!(r.line.fleet.add_call(id, stations[0]));
    assert!(!r.line.fleet.add_call(id, stations[0]), "it is there already");
    assert!(r.line.fleet.add_call(id, stations[1]));
    assert!(r.line.fleet.add_call(id, stations[2]));
    let timetable = &r.line.fleet.timetables()[&id];
    assert_eq!(timetable.find_problem(), None);
    assert_eq!(r.line.fleet.estimate_times(id).as_ref(), Ok(&timetable.calls));
}

/// Two stops beside one long piece of track.
#[test]
fn from_stop_to_stop_it_runs_as_a_train() {
    let mut fleet = Fleet::default();
    fleet.edit(|n| lay(n, vec2(-900.0, 0.0), vec2(900.0, 0.0)));
    let stations = [-500.0, 500.0].map(|x| {
        let network = fleet.network();
        let [from, to] = [-90.0, 90.0].map(|dx| at(network, x + dx, 0.0));
        let wish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };
        let plan = plan_platform(network, network.point_at(from), vec2(0.0, 1.0), network.point_at(to), wish);
        fleet.edit(|n| n.add_platform(plan.platform.expect("it is valid"))).station_id
    });
    let id = fleet.add_timetable();
    assert!(stations.iter().all(|station| fleet.add_call(id, *station)));
    let place = at(fleet.network(), -460.0, 0.0);
    let train = put(&mut fleet, place, true, &LOCAL);
    fleet.give_timetable(train, Some(id));
    pass_time(&mut fleet, 620.0);
    let trip = fleet.train(train).trip().expect("it is under way");
    assert!(!trip.is_shunting);
    fleet.stop(train);
    pass_time(&mut fleet, 60.0);
    let stopped = fleet.train(train);
    assert!(stopped.trip().is_none());
    assert_eq!(stopped.notice(), None, "it waits for nothing");
}

/// Three or four trains on four stations at some times. Returns what is wrong if one of them gets stuck.
fn mix(seed: i64) -> Result<(), String> {
    let mut random = seed as u64;
    let mut pick = |n: u64| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((random >> 33) % n) as i64
    };
    const ORDERS: [&[usize]; 7] = [&[0, 1, 2, 3], &[0, 2, 3], &[0, 1], &[0, 3], &[0, 2], &[0, 1, 3], &[0, 1, 2]];
    let mut r = Railway::new(4);
    let mut trains = Vec::new();
    for (i, (station, is_loop)) in [(0, false), (3, false), (1, true), (2, true)].into_iter().enumerate() {
        if i == 3 && pick(2) == 0 {
            break;
        }
        let order: Vec<usize> = match station {
            0 => ORDERS[pick(7) as usize].to_vec(),
            3 => ORDERS[pick(7) as usize].iter().map(|station| 3 - station).collect(),
            1 => vec![1, 2 + pick(2) as usize],
            _ => vec![2, pick(2) as usize],
        };
        let mut calls = Vec::new();
        let mut at = pick(8);
        for station in order {
            let stay = 1 + pick(5);
            calls.push((station, at, at + stay));
            at += stay + 5;
        }
        let id = r.timetable(&calls, Some(60), true);
        trains.push(r.train(station, is_loop, id));
    }
    // One may well wait for another that stays in a station until its next turn, but not longer.
    let mut last = vec![(None, 0); trains.len()];
    for minute in 1..=180 {
        r.until(minute);
        for (train, (at, since)) in trains.iter().zip(&mut last) {
            let run = r.line.fleet.train(*train).run().unwrap();
            let now = Some((run.turn, run.call, run.arrived));
            if *at != now {
                (*at, *since) = (now, minute);
            } else if minute - *since > 75 {
                let states: Vec<_> = trains.iter().map(|train| r.state(*train)).collect();
                return Err(format!("case {seed}, train {train}: {states:#?}"));
            }
        }
    }
    Ok(())
}

/// Whatever the times are, no train waits for ever. In these cases some did, until all further calls were looked at.
#[test]
fn nobody_gets_stuck() {
    std::thread::scope(|scope| {
        let cases = [3, 8, 1000, 1014, 1018, 1024, 1049, 1062].map(|seed| scope.spawn(move || mix(seed)));
        for case in cases {
            case.join().expect("it does not panic").expect("all go on");
        }
    });
}
