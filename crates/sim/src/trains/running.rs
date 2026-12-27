//! Lets trains run by their timetables.

use super::engine_change::{has_engine, with_engine};
use super::timetable::{Call, DAY, Leg, Run, Timetable};
use super::{Car, Destination, Fleet, Role, StopPoint, Train, Trip, TripKind, TripPlan, Vehicle, vehicle_named};
use crate::math::{Vec2, direction, sum};
use crate::signals::TrackSignal;
use crate::stations::{StationLayout, beyond};
use crate::tracks::{TrackPosition, TrackTravel};
use std::collections::{BTreeMap, HashSet};
use std::iter::successors;

const MINUTE: i64 = 60;
/// Seconds after which a train that found no way looks for one again.
const AGAIN: i64 = 10;
/// How many ways after the present one are looked at, so that no train takes the way from another.
const LEGS_AHEAD: usize = 3;
/// Of so many free places in a station the nearest one is taken.
const MOST_PLACES: usize = 4;
/// A train without a platform needs so many metres more than its length.
const SPARE_TRACK: f32 = 20.0;
/// And stops so many metres before it would be in the way of others.
const CLEAR: f32 = 5.0;
/// Minutes to spare for a train that has to go back to its first station.
const EMPTY_RESERVE: i64 = 10;
/// Seconds before a train leaves a station beyond the map to when it appears there, so that others heed it.
const APPEARS_BEFORE: i64 = 120;
/// Metres from its leading end to the signal then.
const BEFORE_SIGNAL: f32 = 10.0;

/// Minutes before its departure at which a train that waits aside goes to the platform.
const ASIDE_UNTIL: i64 = 15;
/// Seconds until the next departure of a train from which on it makes room for others at the platform.
const LONG_STAY: i64 = 1800;
/// Others heed only what a train does in so many seconds from now. It may stand in a station for hours.
const HEEDED_BEFORE: i64 = 3600;
/// A platform is needed soon if that is in so many seconds.
const SOON: i64 = 600;

// How the time a train takes is guessed: metres per second squared, and what is added for safety.
const GAIN: f32 = 0.35;
const LOSS: f32 = 0.5;
const RESERVE: f32 = 1.1;
const UNTIL_CLEAR: f32 = 20.0;
/// Without a train to go by: its speed in km/h and its length in metres.
const USUAL_SPEED: i32 = 100;
const USUAL_LENGTH: f32 = 60.0;

/// A train that is to leave a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Departure {
    /// Minutes since the midnight before the game began.
    pub minute: i64,
    pub timetable: i32,
    /// None if no train has this turn yet.
    pub train: Option<i32>,
    /// The station it goes to.
    pub to: i32,
    pub platform: Option<i32>,
    /// In seconds.
    pub delay: i64,
}

/// What a train does next by its timetable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextStop {
    /// The station it goes to.
    pub station: i32,
    /// When it is to leave for it, if it stands and waits for that, or else when it is to arrive there. Minutes since
    /// the midnight before the game began.
    pub minute: i64,
    pub is_leaving: bool,
}

impl Fleet {
    pub fn timetables(&self) -> &BTreeMap<i32, Timetable> {
        &self.timetables
    }

    /// What a station with a name is called, also one that is only a name for some track.
    pub fn station_named(&self, id: i32) -> Option<&str> {
        let own = self.network().stations().get(&id).map(|station| station.name.as_str());
        own.or_else(|| self.control().station(id)?.name.as_deref())
    }

    /// Adds an empty one. Returns its number.
    pub fn add_timetable(&mut self) -> i32 {
        let id = self.timetables.keys().next_back().map_or(1, |last| last + 1);
        let number = self.timetables.values().map(|timetable| timetable.number).max().unwrap_or(0) + 1;
        let category = self.categories.of_role(Role::Passenger);
        let timetable = Timetable {
            id,
            category,
            number,
            calls: Vec::new(),
            every: None,
            goes_back: true,
            vehicles: Vec::new(),
            next: None,
        };
        self.timetables.insert(id, timetable);
        id
    }

    /// Changes a timetable. Its trains go on from where they are, as far as that is still in it.
    pub fn change_timetable(&mut self, id: i32, change: impl FnOnce(&mut Timetable)) {
        let Some(timetable) = self.timetables.get_mut(&id) else { return };
        let before = timetable.clone();
        change(timetable);
        timetable.id = id;
        let stations = |timetable: &Timetable| -> Vec<_> {
            timetable.turn().iter().map(|call| (call.station, call.platform)).collect()
        };
        let is_same_way = stations(timetable) == stations(&before);
        let is_as_often = timetable.period() == before.period();
        let trains: Vec<i32> = self.trains_of(id).map(Train::id).collect();
        for train in trains {
            if !is_same_way || !is_as_often {
                self.begin_turn(train, None);
            } else if let Some(run) = &mut self.train_mut(train).run {
                run.again_at = 0;
            }
        }
    }

    /// Lets the trains of a timetable go on to another station after the last one. When they get there is guessed. False
    /// if they are there already.
    pub fn add_call(&mut self, id: i32, station: i32) -> bool {
        const USUAL_TIME: i64 = 5;
        const FROM_NOW: i64 = 10;
        let Some(timetable) = self.timetables.get(&id) else { return false };
        let minute = match timetable.calls.last() {
            Some(last) if last.station == station => return false,
            Some(last) => last.departure + USUAL_TIME,
            // The first one leaves soon, at a round time.
            None => ((self.time().minute() + FROM_NOW).rem_euclid(DAY) + 4) / 5 * 5 % DAY,
        };
        let departure = if timetable.calls.is_empty() { minute } else { minute + 1 };
        let call = Call { station, platform: None, arrival: minute, departure, stay: Call::USUAL_STAY, engine: None };
        self.change_timetable(id, |timetable| timetable.calls.push(call));
        if let Ok(guessed) = self.estimate_times(id)
            && let [.., before, last] = guessed[..]
        {
            self.change_timetable(id, |timetable| {
                let end = timetable.calls.len() - 1;
                let arrival = timetable.calls[end - 1].departure + last.arrival - before.departure;
                timetable.calls[end].arrival = arrival;
                timetable.calls[end].departure = arrival + last.departure - last.arrival;
            });
        }
        true
    }

    pub fn remove_timetable(&mut self, id: i32) {
        self.timetables.remove(&id);
        self.appeared.remove(&id);
        self.passages.retain(|(timetable, _), _| *timetable != id);
        for timetable in self.timetables.values_mut().filter(|timetable| timetable.next == Some(id)) {
            timetable.next = None;
        }
        for train in self.trains_mut().filter(|train| train.run.as_ref().is_some_and(|run| run.timetable == id)) {
            train.run = None;
        }
    }

    /// The trains that run by a timetable.
    pub fn trains_of(&self, timetable: i32) -> impl Iterator<Item = &Train> {
        self.trains().values().filter(move |train| train.run.as_ref().is_some_and(|run| run.timetable == timetable))
    }

    /// Lets a train run by a timetable, or by none.
    pub fn give_timetable(&mut self, id: i32, timetable: Option<i32>) {
        let timetable = timetable.filter(|timetable| self.timetables.contains_key(timetable));
        self.train_mut(id).run = timetable.map(|timetable| Run::new(timetable, 0));
        if timetable.is_some() {
            self.begin_turn(id, None);
        }
    }

    /// Takes a timetable up again after the player has sent the train elsewhere.
    pub fn resume_timetable(&mut self, id: i32) {
        let now = self.time().seconds();
        let Some(run) = self.train(id).run.clone().filter(|run| run.is_aside) else { return };
        let Some(timetable) = self.timetables.get(&run.timetable) else { return };
        let turn = timetable.turn();
        let is_over = turn.last().is_none_or(|last| self.planned(&run, last.arrival) < now);
        let has_left = run.arrived.is_some() && !turn.get(run.call).is_some_and(|c| self.stands_at(self.train(id), c));
        self.stop(id);
        self.train_mut(id).orders.clear();
        if is_over || (has_left && run.call + 1 >= turn.len()) {
            self.begin_turn(id, None);
        } else if let Some(run) = &mut self.train_mut(id).run {
            (run.is_aside, run.again_at) = (false, 0);
            if has_left {
                (run.call, run.arrived) = (run.call + 1, None);
            }
        }
    }

    /// The timetable a train runs by, how far it has got, and the call it is at or on the way to.
    pub fn run_of<'a>(&'a self, train: &'a Train) -> Option<(&'a Timetable, &'a Run, Option<Call>)> {
        let run = train.run.as_ref()?;
        let timetable = self.timetables.get(&run.timetable)?;
        Some((timetable, run, timetable.turn().get(run.call).copied()))
    }

    /// What a train does next, or none if it runs by no timetable or is put aside.
    pub fn next_stop(&self, train: &Train) -> Option<NextStop> {
        let (timetable, run, call) = self.run_of(train).filter(|(_, run, _)| !run.is_aside)?;
        let (call, turn) = (call?, timetable.turn());
        let is_leaving = (run.arrived.is_some() || run.call == 0) && train.trip.is_none();
        let next = turn.get(run.call + 1).filter(|_| is_leaving);
        let (station, minute) = next.map_or((call.station, call.arrival), |next| (next.station, call.departure));
        Some(NextStop { station, minute: run.turn * timetable.period() + minute, is_leaving: next.is_some() })
    }

    /// How late a train is, in seconds, or none if it runs by no timetable. Never less than zero.
    pub fn delay_of(&self, train: &Train) -> Option<i64> {
        let (timetable, run, call) = self.run_of(train)?;
        let Some(call) = call else { return Some(run.late.max(0)) };
        let is_last = run.call + 1 == timetable.turn().len();
        let next = match run.arrived {
            Some(_) if is_last => return Some(run.late.max(0)),
            Some(_) => call.departure,
            None => call.arrival,
        };
        Some(run.late.max(self.time().seconds() - self.planned(run, next)).max(0))
    }

    /// The next trains that leave a station, the first ones first.
    pub fn departures(&self, station: i32, most: usize) -> Vec<Departure> {
        let now = self.time().minute();
        let mut all = Vec::new();
        for timetable in self.timetables.values().filter(|timetable| timetable.find_problem().is_none()) {
            let trains: Vec<&Train> = self.trains_of(timetable.id).collect();
            let has_others = |other: &Timetable| other.next == Some(timetable.id);
            if trains.is_empty() && timetable.vehicles.is_empty() && !self.timetables.values().any(has_others) {
                continue;
            }
            let (calls, period) = (timetable.turn(), timetable.period());
            for (i, call) in calls[..calls.len() - 1].iter().enumerate().filter(|(_, call)| call.station == station) {
                let first = (now - call.departure).div_euclid(period);
                let has_turn = |train: &&&Train, turn| train.run.as_ref().is_some_and(|run| run.turn == turn);
                // Those that are late come from earlier turns.
                let late = trains.iter().filter_map(|train| train.run.as_ref()).map(|run| run.turn);
                let mut turns: Vec<i64> = late.filter(|turn| *turn < first).collect();
                turns.extend(first..=first + DAY / period);
                for turn in turns {
                    let minute = turn * period + call.departure;
                    let train = trains.iter().find(|train| has_turn(train, turn));
                    let is_coming = match train.and_then(|train| train.run.as_ref()) {
                        Some(run) => run.call <= i,
                        None => minute >= now,
                    };
                    if is_coming {
                        all.push(Departure {
                            minute,
                            timetable: timetable.id,
                            train: train.map(|train| train.id()),
                            to: timetable.target_after(i).expect("it has calls"),
                            platform: train
                                .filter(|train| train.run.as_ref().is_some_and(|run| run.call == i))
                                .and_then(|train| self.platform_of(train, station))
                                .or(call.platform),
                            delay: train.and_then(|train| self.delay_of(train)).unwrap_or(0),
                        });
                    }
                }
            }
        }
        all.sort_by_key(|departure| (departure.minute, departure.timetable));
        all.truncate(most);
        all
    }

    /// Seconds until a train may leave, or looks for a way again. None if none is waiting for that.
    pub fn until_departure(&self) -> Option<i64> {
        let now = self.time().seconds();
        let waits = self.trains().values().filter(|train| train.trip.is_none()).filter_map(|train| {
            let (_, run, call) = self.run_of(train).filter(|(_, run, _)| !run.is_aside)?;
            let leaves = run.arrived.zip(call).map(|(since, call)| self.leaves_at(run, since, &call));
            Some(leaves.unwrap_or(now).max(run.again_at) - now)
        });
        let appear = self.timetables.values().filter_map(|timetable| Some(self.next_to_appear(timetable)?.1 - now));
        waits.chain(appear).min().map(|seconds| seconds.max(1))
    }

    /// Fills in the times of a timetable from its first departure on, by the length of the way and its speed limits.
    pub fn estimate_times(&self, id: i32) -> Result<Vec<Call>, String> {
        let timetable = self.timetables.get(&id).ok_or("Takový jízdní řád není")?;
        // By a train of it, or else by what one consists of.
        let made = || {
            let cars = timetable.vehicles.iter().filter_map(|name| vehicle_named(name));
            let cars: Vec<Car> = cars.map(|vehicle| Car { id: 0, vehicle, is_turned: false }).collect();
            (!cars.is_empty()).then(|| Train::new(0, cars))
        };
        let train = self.trains_of(id).next().cloned().or_else(made);
        let mut train = train;
        let uses_tracks = train.as_ref().is_some_and(|train| role(train) == Role::Freight);
        let mut calls = timetable.calls.clone();
        for i in 1..calls.len() {
            if let (Some(engine), Some(own)) = (calls[i - 1].engine, &mut train) {
                *own = with_engine(own, engine);
            }
            let known = train.as_ref().map(|train| (train.top_speed(), train.length()));
            let (speed, length) = known.unwrap_or((USUAL_SPEED, USUAL_LENGTH));
            let from = self.places_from(&calls[i - 1], length, uses_tracks);
            let to = self.places_at(&calls[i], length, uses_tracks);
            let starts = from.iter().flat_map(|place| place.stops.iter().map(|stop| stop.travel));
            let way = self.search_goal(starts, &to, |_| false, f32::INFINITY);
            let Some(way) = way else {
                return Err(format!("Do stanice {} odtud cesta nevede", self.station_name(calls[i].station)));
            };
            let seconds = self.seconds_along(&way.travels, speed) * RESERVE + UNTIL_CLEAR;
            let least = (calls[i].stay as f32 / MINUTE as f32).ceil().max(1.0) as i64;
            let stay = (calls[i].departure - calls[i].arrival).clamp(least, DAY);
            calls[i].arrival = calls[i - 1].departure + (seconds / MINUTE as f32).ceil() as i64;
            calls[i].departure = calls[i].arrival + stay;
        }
        Ok(calls)
    }

    /// Lets trains leave whose time has come. To be called once a second.
    pub(super) fn follow_timetables(&mut self) {
        if self.timetables.is_empty() {
            return;
        }
        self.remember_departures();
        let is_to_look = self.time().seconds() % AGAIN == 0;
        for id in self.in_order() {
            let Some((train, run)) = self.trains().get(&id).and_then(|train| Some((train, train.run.as_ref()?))) else {
                continue;
            };
            if train.trip.is_none() {
                self.follow_timetable(id);
            } else if !run.is_aside && is_to_look && run.again_at <= self.time().seconds() {
                if run.ahead.is_empty() {
                    self.plan_legs(id);
                }
                self.change_place(id);
            }
        }
        if is_to_look {
            self.clear_platforms();
        }
        self.put_spare_away();
        self.let_vanish();
        self.let_appear();
    }

    /// Whether trains of a timetable are gone after their last station.
    pub fn leaves_map(&self, timetable: &Timetable) -> bool {
        let last = if timetable.goes_back { timetable.calls.first() } else { timetable.calls.last() };
        last.and_then(|call| self.control().station(call.station)).is_some_and(|station| station.is_beyond)
    }

    /// Whether a train is gone once it is where its timetable leads.
    pub(super) fn is_leaving_map(&self, train: &Train) -> bool {
        self.run_of(train).is_some_and(|(timetable, run, _)| !run.is_aside && self.leaves_map(timetable))
    }

    /// Takes trains off that are at their last station beyond the map, all of them.
    fn let_vanish(&mut self) {
        let is_gone = |train: &&Train| {
            let Some((timetable, run, Some(call))) = self.run_of(train) else { return false };
            let is_last = run.call > 0 && run.call + 1 == timetable.turn().len() && !run.is_aside;
            let station = self.control().station(call.station).filter(|station| is_last && station.is_beyond);
            station.is_some_and(|station| train.segments().all(|segment| station.segments.contains(&segment)))
        };
        let gone: Vec<i32> = self.trains().values().filter(is_gone).map(Train::id).collect();
        for id in gone {
            if self.train(id).run.as_ref().is_some_and(|run| run.arrived.is_none()) {
                self.remember_arrival(id);
            }
            self.remove(id);
        }
    }

    /// The next turn of a timetable that a train appears for, and when, in seconds of the game. None if its trains do not
    /// come by themselves.
    fn next_to_appear(&self, timetable: &Timetable) -> Option<(i64, i64)> {
        let first = timetable.calls.first().filter(|_| !timetable.vehicles.is_empty())?;
        if timetable.find_problem().is_some() || !self.control().station(first.station)?.is_beyond {
            return None;
        }
        let (period, begins) = (timetable.period() * MINUTE, first.departure * MINUTE);
        // Those that should have come before the game knew the timetable do not come any more.
        let last = self.appeared.get(&timetable.id).copied();
        let turn =
            last.map_or_else(|| (self.time().seconds() - begins + period - 1).div_euclid(period), |last| last + 1);
        Some((turn, turn * period + begins - APPEARS_BEFORE))
    }

    /// Puts trains into stations beyond the map whose time has nearly come.
    fn let_appear(&mut self) {
        let now = self.time().seconds();
        let mut due: Vec<(i64, i32, i64)> = Vec::new();
        for timetable in self.timetables.values() {
            let Some((turn, from)) = self.next_to_appear(timetable) else { continue };
            // One that finds no room looks for it again a little later.
            if now >= from && (now == from || now % AGAIN == 0) {
                due.push((from, timetable.id, turn));
            }
        }
        due.sort_unstable();
        for (_, timetable, turn) in due {
            self.appear(timetable, turn);
        }
        let known: Vec<(i32, i64)> = self
            .timetables
            .values()
            .filter(|timetable| !self.appeared.contains_key(&timetable.id))
            .filter_map(|timetable| Some((timetable.id, self.next_to_appear(timetable)?.0 - 1)))
            .collect();
        self.appeared.extend(known);
    }

    /// Puts a train of a timetable into its first station if there is room.
    fn appear(&mut self, id: i32, turn: i64) {
        let timetable = &self.timetables[&id];
        let vehicles: Vec<Vehicle> = timetable.vehicles.iter().filter_map(|name| vehicle_named(name)).collect();
        let length: f32 = sum(vehicles.iter().map(|vehicle| vehicle.length));
        let Some(station) = self.control().station(timetable.calls[0].station) else { return };
        let network = self.network();
        let at = beyond::tracks_beyond(network, station, true).into_iter().find_map(|track| {
            let ahead = beyond::before_exit(network, &track)?;
            let whole = self.length_of(ahead);
            let middle = whole - BEFORE_SIGNAL - length / 2.0;
            let place = TrackPosition::new(ahead.segment_id, ahead.along(whole, middle));
            (middle > length / 2.0 && self.find_problem(place, &vehicles).is_none()).then_some((place, ahead.forward))
        });
        let Some((place, forward)) = at else { return };
        let Ok(train) = self.place(place, forward, &vehicles) else { return };
        self.appeared.insert(id, turn);
        let now = self.time().seconds();
        // Its ways are looked for a little later, so that it does not all happen at once.
        self.train_mut(train).run = Some(Run { arrived: Some(now), ..Run::new(id, turn) });
        self.remember_arrival(train);
    }

    /// Lets a train that has come to its last station go on by the next timetable. False if there is none.
    fn take_next(&mut self, id: i32) -> bool {
        let Some((timetable, run, _)) = self.run_of(self.train(id)) else { return false };
        let calls = timetable.turn();
        let Some((next, end)) = timetable.next.and_then(|next| self.timetables.get(&next)).zip(calls.last()) else {
            return false;
        };
        let Some(first) = next.calls.first() else { return false };
        let period = next.period() * MINUTE;
        let turn = (self.planned(run, end.arrival) - first.departure * MINUTE + period - 1).div_euclid(period);
        self.train_mut(id).run = Some(Run::new(next.id, turn));
        self.plan_legs(id);
        true
    }

    /// After the last station: by the next timetable, by the next turn of the same one, or no more.
    fn finish(&mut self, id: i32, turn: i64) {
        if self.take_next(id) {
            return;
        }
        let comes_by_itself = self.run_of(self.train(id)).is_some_and(|(own, ..)| !own.vehicles.is_empty());
        if comes_by_itself {
            // Another train comes for the next turn.
            self.train_mut(id).run = None;
        } else {
            self.begin_turn(id, Some(turn));
        }
    }

    /// Sends a train that waits to another place in the station if that is free and the one it was to go to is not.
    fn change_place(&mut self, id: i32) {
        let train = self.train(id);
        let Some(trip) = train.trip.as_ref().filter(|trip| train.speed == 0.0 && !trip.is_cancelled) else { return };
        let Some((timetable, run, Some(call))) = self.run_of(train) else { return };
        if trip.problem.is_none() || trip.gives_way || run.goals.len() < 2 {
            return;
        }
        // Others that are to come there can still go elsewhere, too.
        let Ok(plan) = self.find_way_to(train, &call, self.call_after(timetable, run.call), MOST_PLACES, false) else {
            return;
        };
        let under = self.under(train, &plan.path, &train.segments().collect());
        let is_free = under.iter().all(|id| train.is_on(*id) || !self.control().is_taken(*id));
        if is_free && !plan.reverses && plan.path.last() != trip.path.last() {
            self.leave(id, &plan);
        }
    }

    fn follow_timetable(&mut self, id: i32) {
        let now = self.time().seconds();
        let train = self.train(id);
        let Some((timetable, run, _)) = self.run_of(train) else { return };
        if run.is_aside {
            return;
        }
        if now < run.again_at {
            // It may be long until it goes back to its first station.
            if run.ahead.is_empty() && (now + i64::from(id)) % AGAIN == 0 {
                self.plan_legs(id);
            }
            return;
        }
        if let Some((_, problem)) = timetable.find_problem() {
            return self.try_again(id, problem.into());
        }
        let turn = timetable.turn();
        let Some(call) = turn.get(run.call).copied() else { return self.finish(id, run.turn) };
        let Some(since) = run.arrived else {
            if self.stands_at(train, &call) {
                return self.note_arrival(id);
            }
            if train.is_spare {
                // It has waited aside long enough.
                self.train_mut(id).is_spare = false;
                return self.follow_timetable(id);
            }
            return match self.find_way_to(train, &call, self.call_after(timetable, run.call), MOST_PLACES, true) {
                Ok(plan) => self.leave(id, &plan),
                // From a siding it may have to turn round on its way.
                Err(problem) if run.call == 0 => {
                    let blocked = self.blocked_for(id, &Destination::default());
                    let places = self.places_for(train, &call, self.call_after(timetable, run.call));
                    match places.iter().find_map(|place| self.way_round(train, place, &blocked)) {
                        Some(plans) => self.shunt(id, plans),
                        None => self.try_again(id, problem),
                    }
                }
                Err(problem) => self.try_again(id, problem),
            };
        };
        if let Some(engine) = call.engine.filter(|engine| !has_engine(train, *engine))
            && let Some(next) = turn.get(run.call + 1).copied()
        {
            return self.change_engine(id, since, engine, &call, &next);
        }
        let is_time = now >= self.leaves_at(run, since, &call);
        let Some(next) = turn.get(run.call + 1) else {
            if is_time {
                self.finish(id, run.turn);
            }
            return;
        };
        if is_time {
            let late = now - self.planned(run, call.departure);
            match self.find_way_to(train, next, self.call_after(timetable, run.call + 1), MOST_PLACES, true) {
                Ok(plan) => {
                    if let Some(run) = &mut self.train_mut(id).run {
                        (run.call, run.arrived, run.late) = (run.call + 1, None, late);
                    }
                    self.leave(id, &plan);
                }
                Err(problem) => self.try_again(id, problem),
            }
        } else if run.ahead.is_empty() && (now + i64::from(id)) % AGAIN == 0 {
            self.plan_legs(id);
        }
    }

    /// Remembers the ways a train is going to take after its trip, or from where it stands.
    pub(super) fn plan_legs(&mut self, id: i32) {
        let train = self.train(id);
        let (mut goals, mut ahead) = (Vec::new(), Vec::new());
        if let Some((timetable, run, _)) = self.run_of(train).filter(|(_, run, _)| !run.is_aside) {
            let turn = timetable.turn();
            if train.trip.is_some() {
                let call = turn.get(run.call);
                let then = self.call_after(timetable, run.call);
                goals = call.map_or_else(Vec::new, |call| self.places_for(train, call, then));
            }
            let next = if run.arrived.is_some() || train.trip.is_some() { run.call + 1 } else { run.call };
            let mut at = match &train.trip {
                Some(trip) => self.after(train, &trip.path, trip.stop, false),
                None => train.clone(),
            };
            // All that is to come, with when the train sets out for it.
            let mut calls: Vec<(Call, i64)> = Vec::new();
            for i in next..turn.len() {
                let leaves = i.checked_sub(1).map_or(run.again_at, |before| self.planned(run, turn[before].departure));
                calls.push((turn[i], leaves));
            }
            let end = turn.last().map_or(0, |last| self.planned(run, last.arrival));
            let after = match timetable.next.and_then(|next| self.timetables.get(&next)) {
                Some(next) => Some(next),
                None if !timetable.vehicles.is_empty() || self.leaves_map(timetable) => None,
                None => Some(timetable),
            };
            if let Some(after) = after {
                let (turn, period) = (after.turn(), after.period() * MINUTE);
                let first = turn.first().map_or(0, |first| first.departure * MINUTE);
                let begins = first + (end - first + period - 1).div_euclid(period) * period;
                for (i, call) in turn.iter().enumerate() {
                    let before = turn[i.saturating_sub(1)].departure * MINUTE - first;
                    calls.push((*call, begins + before));
                }
            }
            let is_soon = |(_, leaves): &&(Call, i64)| *leaves <= self.time().seconds() + HEEDED_BEFORE;
            let calls: Vec<Call> = calls.iter().take_while(is_soon).map(|(call, _)| *call).collect();
            // It may have another locomotive after the station it is in or comes to.
            let mut engine = next.checked_sub(1).and_then(|here| turn.get(here)?.engine);
            for (i, call) in calls.iter().enumerate() {
                if let Some(engine) = engine {
                    at = with_engine(&at, engine);
                }
                engine = call.engine;
                if ahead.len() == LEGS_AHEAD {
                    break;
                }
                // A turn often begins where the one before has ended.
                if self.stands_at(&at, call) {
                    continue;
                }
                let then = calls[i..].iter().find(|later| later.station != call.station).copied();
                let Ok(plan) = self.find_way_to(&at, call, then, 1, true) else { break };
                at = self.after(&at, &plan.path, plan.stop, plan.reverses);
                let goals = self.places_for(&at, call, then);
                ahead.push(Leg { trip: Trip::new(plan.destination, plan.kind, plan.path, plan.stop), goals });
            }
        }
        if let Some(run) = &mut self.train_mut(id).run {
            (run.goals, run.ahead) = (goals, ahead);
        }
    }

    fn leave(&mut self, id: i32, plan: &TripPlan) {
        self.set_out(id, plan);
        if let Some(run) = &mut self.train_mut(id).run {
            run.problem = None;
        }
        self.plan_legs(id);
    }

    pub(super) fn try_again(&mut self, id: i32, problem: String) {
        let at = self.time().seconds() + AGAIN;
        if let Some(run) = &mut self.train_mut(id).run {
            (run.problem, run.again_at) = (Some(problem), at);
        }
    }

    /// A trip of a train has ended, where it was to end or before.
    pub(super) fn note_end(&mut self, id: i32, is_there: bool) {
        // It may have gone on already to where it is to be.
        let ended = self.train(id).run.as_ref().filter(|_| !is_there || self.train(id).trip.is_none());
        let Some(run) = ended.filter(|run| !run.is_aside && run.arrived.is_none()) else {
            return;
        };
        if self.train(id).is_spare {
            return;
        }
        if is_there {
            debug_assert!(self.timetables.contains_key(&run.timetable));
            self.note_arrival(id);
        } else {
            let notice = self.train(id).notice.clone();
            self.try_again(id, notice.unwrap_or_default());
        }
    }

    fn note_arrival(&mut self, id: i32) {
        let now = self.time().seconds();
        let Some((_, run, Some(call))) = self.run_of(self.train(id)) else { return };
        // It may well be long before its time where it begins.
        let late = if run.call == 0 { 0 } else { now - self.planned(run, call.arrival) };
        if let Some(run) = &mut self.train_mut(id).run {
            (run.arrived, run.late, run.problem, run.again_at) = (Some(now), late, None, 0);
        }
        self.remember_arrival(id);
        self.plan_legs(id);
    }

    /// Where a train may stand at the first station of its timetable.
    pub(super) fn places_to_begin(&self, train: &Train) -> Vec<Destination> {
        let Some((timetable, ..)) = self.run_of(train) else { return Vec::new() };
        let first = timetable.calls.first();
        first.map_or_else(Vec::new, |call| self.places_for(train, call, self.call_after(timetable, 0)))
    }

    /// Lets a train that has long to wait for its next departure make room where another one finds no place.
    fn clear_platforms(&mut self) {
        let now = self.time().seconds();
        // Those that stay for some time, with when they leave.
        let mut idle: Vec<(i64, &Train)> = Vec::new();
        for train in self.trains().values().filter(|train| train.trip.is_none() && !train.is_spare) {
            let Some((timetable, run, _)) = self.run_of(train).filter(|(_, run, _)| !run.is_aside && run.call == 0)
            else {
                continue;
            };
            let leaves = timetable.calls.first().map_or(0, |call| self.planned(run, call.departure));
            if leaves - now > SOON {
                idle.push((leaves, train));
            }
        }
        let is_long = |leaves: i64| leaves - now > LONG_STAY;
        if !idle.iter().any(|(leaves, _)| is_long(*leaves)) {
            return;
        }
        let tracks = || self.control().stations().iter().flat_map(|station| &station.tracks);
        let track_of = |segment: i32| tracks().position(|track| track.segments.contains(&segment));
        let filled: Vec<(Option<usize>, i64, i32)> = idle
            .iter()
            .flat_map(|(leaves, train)| train.segments().map(|segment| (track_of(segment), *leaves, train.id)))
            .filter(|(track, ..)| track.is_some())
            .collect();
        let wanted = self.trains().values().filter_map(|train| train.run.as_ref().filter(|run| !run.is_aside));
        let wanted = wanted.flat_map(|run| [&run.goals].into_iter().chain(run.ahead.iter().map(|leg| &leg.goals)));
        // Those that wait aside need a place soon, too.
        let is_back_soon = |train: &&Train| {
            let is_there =
                train.trip.is_some() || train.run.as_ref().is_none_or(|run| run.call > 0 || run.arrived.is_some());
            !is_there && self.next_departure(train).is_some_and(|leaves| leaves <= now + SOON)
        };
        let back = self.trains().values().filter(is_back_soon).map(|train| self.places_to_begin(train));
        // And those that are about to appear.
        let appearing = self.timetables.values().filter_map(|timetable| {
            let (turn, from) = self.next_to_appear(timetable)?;
            let call = timetable.calls.get(1).filter(|_| from <= now + SOON)?;
            let comes = (turn * timetable.period() + call.arrival) * MINUTE;
            let length = sum(timetable.vehicles.iter().filter_map(|name| vehicle_named(name)).map(|v| v.length));
            (comes <= now + 2 * SOON).then(|| self.places_at(call, length, false))
        });
        let others: Vec<_> = back.chain(appearing).collect();
        let mut going = Vec::new();
        for goals in wanted.chain(&others).filter(|goals| !goals.is_empty()) {
            let ends = goals.iter().flat_map(|goal| &goal.stops).map(|stop| track_of(stop.travel.segment_id));
            let ends: HashSet<Option<usize>> = ends.collect();
            if ends.iter().all(|end| filled.iter().any(|(track, ..)| track == end)) {
                // The one that has longest to wait goes.
                let standing = filled.iter().filter(|(track, leaves, _)| ends.contains(track) && is_long(*leaves));
                going.extend(standing.max_by_key(|(_, leaves, id)| (*leaves, *id)).map(|(.., id)| *id));
            }
        }
        going.sort_unstable();
        going.dedup();
        for id in going {
            let Some(plans) = self.way_aside(self.train(id)) else { continue };
            self.wait_aside(id);
            self.shunt(id, plans);
        }
    }

    /// Lets a train stay where it is until it has to go to its first station.
    pub(super) fn wait_aside(&mut self, id: i32) {
        let Some((timetable, run, _)) = self.run_of(self.train(id)) else { return };
        let leaves = timetable.calls.first().map_or(0, |call| call.departure);
        let at = self.planned(run, leaves - ASIDE_UNTIL);
        if let Some(run) = &mut self.train_mut(id).run {
            (run.again_at, run.arrived) = (at, None);
            run.goals.clear();
            run.ahead.clear();
        }
        self.train_mut(id).is_spare = true;
    }

    /// Whatever the player tells a train goes before its timetable.
    pub(super) fn put_aside(&mut self, id: i32) {
        if let Some(run) = &mut self.train_mut(id).run {
            (run.is_aside, run.problem) = (true, None);
            run.goals.clear();
            run.ahead.clear();
        }
    }

    /// Gives a train the next turn of its timetable that no other one has: the one after this, or else the next one to
    /// leave.
    fn begin_turn(&mut self, id: i32, after: Option<i64>) {
        let now = self.time().seconds();
        let Some((timetable, own, _)) = self.run_of(self.train(id)) else { return };
        let own = own.timetable;
        let calls = timetable.turn();
        let (begin, end) = (calls.first().copied(), calls.last().copied());
        let (first, period) =
            (timetable.turn().first().map_or(0, |call| call.departure * MINUTE), timetable.period() * MINUTE);
        let taken: Vec<i64> =
            self.trains_of(own).filter(|t| t.id() != id).filter_map(|t| t.run.as_ref()).map(|run| run.turn).collect();
        let mut turn = after.map_or_else(|| (now - first + period - 1).div_euclid(period), |after| after + 1);
        // One that is late takes the last one that should have left already.
        while taken.contains(&turn) || first + (turn + 1) * period <= now {
            turn += 1;
        }
        let mut run = Run::new(own, turn);
        // It stays where it is until it has to go back to its first station.
        if after.is_some()
            && let Some((begin, end)) = begin.zip(end)
            && !self.stands_at(self.train(id), &begin)
        {
            run.again_at = self.planned(&run, begin.departure - (end.arrival - begin.departure) - EMPTY_RESERVE);
        }
        self.train_mut(id).run = Some(run);
        self.plan_legs(id);
    }

    /// When something is to happen in a turn, in seconds of the game.
    fn planned(&self, run: &Run, minute: i64) -> i64 {
        let period = self.timetables.get(&run.timetable).map_or(DAY, Timetable::period);
        (run.turn * period + minute) * MINUTE
    }

    fn leaves_at(&self, run: &Run, since: i64, call: &Call) -> i64 {
        self.planned(run, call.departure).max(since + call.stay)
    }

    /// When a train is to leave the station where it is, or comes to next.
    pub(super) fn next_departure(&self, train: &Train) -> Option<i64> {
        let (_, run, call) = self.run_of(train).filter(|(_, run, _)| !run.is_aside)?;
        let leaves = self.planned(run, call?.departure);
        Some(if run.arrived.is_none() && train.trip.is_none() { leaves.min(run.again_at) } else { leaves })
    }

    /// The best way to a call: to a free place if there is one. That may be one others are going to, unless they
    /// are to be heeded. `then` is where the train goes after that, and `most` how many
    /// free places are compared.
    pub(super) fn find_way_to(
        &self,
        train: &Train,
        call: &Call,
        then: Option<Call>,
        most: usize,
        heeds_others: bool,
    ) -> Result<TripPlan, String> {
        let name = self.station_name(call.station);
        let Some(station) = self.control().station(call.station) else {
            return Err("Stanice z jízdního řádu už tu není".into());
        };
        let places = self.places_for(train, call, then);
        if places.is_empty() {
            return Err(match call.platform {
                Some(number) => format!("Stanice {name} nemá nástupiště {number}"),
                None => format!("Stanice {name} nemá kolej, na kterou by se vlak vešel"),
            });
        }
        let reserved = if heeds_others { self.reserved(train) } else { HashSet::new() };
        // Within a station it only shunts to another track. A stop has no others.
        let is_inside = !station.is_stop && train.segments().all(|segment| station.segments.contains(&segment));
        let kinds = if is_inside { &[TripKind::Shunting, TripKind::Train][..] } else { &[TripKind::Train] };
        let own: HashSet<i32> = train.segments().collect();
        // A free place behind a train that stays in the station is no use. Nor is one behind a train that waits, for one that
        // looks for another place because it waits itself: they may wait for each other.
        let stays = |other: &Train| {
            other.trip.as_ref().is_none_or(|trip| !heeds_others && other.speed == 0.0 && trip.problem.is_some())
        };
        let standing: HashSet<i32> = self
            .trains()
            .values()
            .filter(|other| other.id != train.id && stays(other))
            .flat_map(|other| other.segments().chain(self.control().fouled_by(other.id)))
            .filter(|segment| station.segments.contains(segment) && !own.contains(segment))
            .collect();
        let (mut free, mut closed, mut others, mut problem) = (Vec::new(), Vec::new(), Vec::new(), None);
        for place in &places {
            let plans = kinds.iter().map(|kind| self.plan_for(train, place, Some(*kind)));
            let mut refused = None;
            let Some(plan) = plans.into_iter().find_map(|plan| match plan.problem {
                None => Some(plan),
                Some(why) => {
                    refused = Some(why);
                    None
                }
            }) else {
                problem = problem.or(refused);
                continue;
            };
            let under = self.under(train, &plan.path, &own);
            let is_taken = |id: &i32| reserved.contains(id) || (!own.contains(id) && self.control().is_taken(*id));
            if under.iter().any(is_taken) || plan.path.iter().any(|t| standing.contains(&t.segment_id)) {
                others.push(plan);
            } else if plan.path.last().is_some_and(|end| !self.leads_out(*end, station, &standing)) {
                closed.push(plan);
            } else {
                free.push(plan);
                if free.len() == most {
                    break;
                }
            }
        }
        let nearest = |plans: Vec<TripPlan>| plans.into_iter().min_by(|a, b| a.length.total_cmp(&b.length));
        nearest(free)
            .or_else(|| nearest(closed))
            .or_else(|| nearest(others))
            .ok_or_else(|| format!("Do stanice {name}: {}", problem.unwrap_or_default()))
    }

    /// Whether a train could go on ahead from here, or its track ends. False if others stand on every way.
    fn leads_out(&self, from: TrackTravel, station: &StationLayout, standing: &HashSet<i32>) -> bool {
        let (mut open, mut seen) = (vec![from], HashSet::from([from]));
        while let Some(travel) = open.pop() {
            let next = self.network().continuations(travel);
            if next.is_empty() || !station.segments.contains(&travel.segment_id) {
                return true;
            }
            open.extend(next.into_iter().filter(|t| !standing.contains(&t.segment_id) && seen.insert(*t)));
        }
        false
    }

    /// Where other trains are going to stand.
    pub(super) fn reserved(&self, train: &Train) -> HashSet<i32> {
        let others = self.trains().values().filter(|other| other.id != train.id);
        others
            .filter_map(|other| Some((other, other.trip.as_ref()?)))
            .flat_map(|(other, trip)| self.under(other, &trip.path, &other.segments().collect()))
            .collect()
    }

    /// A place where a train could stand for a call, clear of all others.
    pub(super) fn free_place(&self, call: &Call, then: &Call, train: &Train) -> Option<TrackPosition> {
        /// Metres from one place to the next that is tried.
        const STEP: f32 = 10.0;
        let network = self.network();
        let station = self.control().station(call.station)?;
        let is_wanted = |number: &i32| call.platform.is_none_or(|wanted| wanted == *number);
        let mut tracks: Vec<_> = station.tracks.iter().filter(|track| track.length >= train.length()).collect();
        let vehicles: Vec<Vehicle> = train.cars().iter().map(|car| car.vehicle).collect();
        let is_goods = role(train) == Role::Freight;
        let leaving = call.engine.map(|engine| with_engine(train, engine));
        let leading = self.leading_to(leaving.as_ref().unwrap_or(train), then);
        // Goods trains stay away from platforms.
        tracks.sort_by_key(|track| track.platforms.iter().any(is_wanted) == is_goods);
        let has_platform = |number: Option<i32>| {
            let there = station.platforms.iter().map(|id| network.platforms()[id].number);
            number.is_none_or(|wanted| there.into_iter().any(|number| number == wanted))
        };
        // The tracks of a station may lie beside platforms of another one.
        let is_beside = |at: Vec2| {
            let platforms = station.platforms.iter().map(|id| &network.platforms()[id]);
            platforms.into_iter().any(|platform| is_wanted(&platform.number) && platform.is_beside(at))
        };
        let must_have = !is_goods && !station.platforms.is_empty() && has_platform(call.platform);
        tracks.into_iter().filter(|track| !must_have || track.platforms.iter().any(is_wanted)).find_map(|track| {
            let middle = network.find(track.place, 1.0)?;
            let ahead = direction(network.heading_at(middle));
            let around =
                (0..60).map(|i| track.place + ahead * STEP * (i / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 });
            around
                .filter_map(|at| network.find(at, 2.0))
                .filter(|at| track.segments.contains(&at.segment_id))
                .filter(|at| {
                    [true, false].iter().any(|ahead| leading.contains(&TrackTravel::new(at.segment_id, *ahead)))
                })
                .filter(|at| !must_have || is_beside(network.point_at(*at)))
                .find(|at| self.find_problem(*at, &vehicles).is_none())
        })
    }

    /// Where a train may set out from.
    pub(super) fn places_from(&self, call: &Call, length: f32, uses_tracks: bool) -> Vec<Destination> {
        match self.control().station(call.station).filter(|station| station.is_beyond) {
            Some(station) => beyond::tracks_beyond(self.network(), station, true)
                .iter()
                .filter_map(|track| self.ends_of_track(track))
                .collect(),
            None => self.places_at(call, length, uses_tracks),
        }
    }

    /// Where a train goes after a call: by its own timetable, or by the one it goes on with.
    fn call_after(&self, timetable: &Timetable, call: usize) -> Option<Call> {
        let turn = timetable.turn();
        let here = turn.get(call)?.station;
        let next = timetable.next.and_then(|next| self.timetables.get(&next)).map_or_else(Vec::new, Timetable::turn);
        turn.iter().skip(call).chain(&next).find(|later| later.station != here).copied()
    }

    /// The places for a call that a train can go on from, or all if there are none.
    fn places_for(&self, train: &Train, call: &Call, then: Option<Call>) -> Vec<Destination> {
        let places = self.places_at(call, train.length(), role(train) == Role::Freight);
        let Some(then) = then.filter(|_| !places.is_empty()) else { return places };
        // It may leave with another locomotive.
        let leaving = call.engine.map(|engine| with_engine(train, engine));
        let leading = self.leading_to(leaving.as_ref().unwrap_or(train), &then);
        let mut open = places.clone();
        for place in &mut open {
            let goes_on = |t: TrackTravel| leading.contains(&t) || leading.contains(&t.reversed());
            place.stops.retain(|stop| goes_on(stop.travel));
        }
        open.retain(|place| !place.stops.is_empty());
        if open.is_empty() { places } else { open }
    }

    /// All track, with directions, from which a train can get to a call without turning round.
    fn leading_to(&self, train: &Train, call: &Call) -> HashSet<TrackTravel> {
        let places = self.places_at(call, train.length(), role(train) == Role::Freight);
        let mut open: Vec<TrackTravel> = places.iter().flat_map(|place| &place.stops).map(|stop| stop.travel).collect();
        let mut leading: HashSet<TrackTravel> = open.iter().copied().collect();
        while let Some(travel) = open.pop() {
            let before = self.network().continuations(travel.reversed()).into_iter().map(TrackTravel::reversed);
            open.extend(before.filter(|t| !self.is_dark(train, *t) && leading.insert(*t)));
        }
        leading
    }

    /// The places a train of this length can stop at, along platforms or on tracks without one.
    pub(super) fn places_at(&self, call: &Call, length: f32, uses_tracks: bool) -> Vec<Destination> {
        let network = self.network();
        let Some(station) = self.control().station(call.station) else { return Vec::new() };
        if station.is_beyond {
            let tracks = beyond::tracks_beyond(network, station, false);
            let fits =
                |track: &&Vec<i32>| sum(track.iter().map(|id| network.curve(*id).length)) >= length + SPARE_TRACK;
            return tracks.iter().filter(fits).filter_map(|track| self.ends_of_track(track)).collect();
        }
        let platforms = station.platforms.iter().map(|id| &network.platforms()[id]);
        let mut platforms: Vec<_> =
            platforms.filter(|platform| call.platform.is_none_or(|number| platform.number == number)).collect();
        platforms.sort_by_key(|platform| (platform.number, platform.id));
        // Only where it is too long for all of them does some of it stand outside.
        if platforms.iter().any(|platform| platform.length() >= length) {
            platforms.retain(|platform| platform.length() >= length);
        }
        let beside = || platforms.iter().flat_map(|platform| Destination::along(network, platform, length)).collect();
        if call.platform.is_some() || (!uses_tracks && !platforms.is_empty()) {
            return beside();
        }
        let mut tracks: Vec<_> = station.tracks.iter().filter(|track| track.length >= length + SPARE_TRACK).collect();
        if tracks.iter().any(|track| track.platforms.is_empty()) {
            tracks.retain(|track| track.platforms.is_empty());
        }
        tracks.iter().filter_map(|track| self.ends_of_track(&track.segments)).collect()
    }

    /// Before the signals at both ends of a track, or clear of the switches there.
    pub(super) fn ends_of_track(&self, segments: &[i32]) -> Option<Destination> {
        let network = self.network();
        let is_within = |t: &TrackTravel| segments.contains(&t.segment_id);
        let is_end = |t: &TrackTravel| !network.continuations(*t).iter().any(is_within);
        let has_signal = |t: &TrackTravel| network.signal_at_end(*t).is_some_and(TrackSignal::is_main);
        let travels = segments.iter().flat_map(|id| [true, false].map(|forward| TrackTravel::new(*id, forward)));
        let stop = |end: TrackTravel| {
            let before = |t: &TrackTravel| {
                network.continuations(t.reversed()).into_iter().map(|t| t.reversed()).find(|t| is_within(t))
            };
            let mut way = successors(Some(end), before).take(segments.len());
            let travel = way.find(has_signal).unwrap_or(end);
            let length = self.length_of(travel);
            let room = if has_signal(&travel) { 0.0 } else { self.control().fouling_length(travel) + CLEAR };
            let along = (length - room).max(length / 2.0);
            StopPoint { travel, point: network.curve(travel.segment_id).point_at(travel.along(length, along)) }
        };
        let stops: Vec<_> = travels.filter(is_end).map(stop).collect();
        (!stops.is_empty()).then(|| Destination { stops, ..Destination::default() })
    }

    /// Whether a train stands where a call wants it.
    fn stands_at(&self, train: &Train, call: &Call) -> bool {
        let Some(station) = self.control().station(call.station).filter(|_| train.speed == 0.0) else { return false };
        if call.platform.is_none() && (role(train) == Role::Freight || station.platforms.is_empty()) {
            return train.segments().all(|segment| station.segments.contains(&segment));
        }
        self.platforms_beside(train, station).any(|number| call.platform.is_none_or(|wanted| wanted == number))
    }

    /// The number of the platform a train stands at.
    fn platform_of(&self, train: &Train, station: i32) -> Option<i32> {
        let station = self.control().station(station).filter(|_| train.speed == 0.0)?;
        self.platforms_beside(train, station).next()
    }

    fn platforms_beside<'a>(&'a self, train: &Train, station: &'a StationLayout) -> impl Iterator<Item = i32> + 'a {
        let stances = self.stances_of(train);
        let middle = stances[stances.len() / 2].middle();
        let platforms = station.platforms.iter().map(|id| &self.network().platforms()[id]);
        platforms.filter(move |platform| platform.is_beside(middle)).map(|platform| platform.number)
    }

    fn station_name(&self, id: i32) -> String {
        self.control().station(id).map_or_else(|| "?".into(), |station| station.shown_name().to_owned())
    }

    /// How long a train takes from a stand to a stand, all along a way.
    fn seconds_along(&self, way: &[TrackTravel], top_speed: i32) -> f32 {
        let control = self.control();
        let lengths: Vec<f32> = way.iter().map(|travel| self.length_of(*travel)).collect();
        let limits: Vec<f32> = way
            .iter()
            .map(|travel| {
                let known = [control.speed_on(*travel), control.line_speed_on(*travel)];
                known.into_iter().filter(|speed| *speed > 0).fold(top_speed, i32::min) as f32 / 3.6
            })
            .collect();
        // The speed at the beginning of each segment and at the end of the last one.
        let mut speeds = vec![0.0; way.len() + 1];
        for i in 1..way.len() {
            let reached = (speeds[i - 1] * speeds[i - 1] + 2.0 * GAIN * lengths[i - 1]).sqrt();
            speeds[i] = f32::min(reached, limits[i - 1].min(limits[i]));
        }
        for i in (0..way.len()).rev() {
            speeds[i] = f32::min(speeds[i], (speeds[i + 1] * speeds[i + 1] + 2.0 * LOSS * lengths[i]).sqrt());
        }
        sum((0..way.len()).map(|i| {
            let (from, to, length) = (speeds[i], speeds[i + 1], lengths[i]);
            // As fast as it can get before it has to brake.
            let peak = ((2.0 * GAIN * LOSS * length + LOSS * from * from + GAIN * to * to) / (GAIN + LOSS)).sqrt();
            let peak = peak.min(limits[i]).max(from).max(to).max(0.1);
            let changing = (peak * peak - from * from) / (2.0 * GAIN) + (peak * peak - to * to) / (2.0 * LOSS);
            (peak - from) / GAIN + (peak - to) / LOSS + (length - changing).max(0.0) / peak
        }))
    }
}

fn role(train: &Train) -> Role {
    super::precedence::role_of(train)
}
