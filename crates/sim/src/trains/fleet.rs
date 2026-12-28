use super::dispatcher::{end_trip, stops};
use super::driver::Progress;
use super::engine_change::WORK;
use super::train::SwitchLimit;
use super::{
    Car, Categories, Destination, GameTime, Order, Passage, PassedStop, Run, Stance, StopPoint, Timetable, Train,
    TrainStep, Trip, TripKind, TripPlan, Vehicle, vehicle_named,
};
use crate::math::{Vec2, normalized, sum};
use crate::signals::{Fouled, Interlocking, NamedPlace, TrackSignal};
use crate::stations::BUFFER_STOP_REACH;
use crate::tracks::{TrackNetwork, TrackPosition, TrackTravel};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::f32::consts::PI;

/// All trains and where they are, to be kept in a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedFleet {
    pub trains: Vec<SavedTrain>,
    pub next_id: i32,
    pub next_car: i32,
    /// Left out if it is the usual list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categories: Option<Categories>,
    /// Left out as long as it is that of a new game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<GameTime>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timetables: Vec<Timetable>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub appeared: BTreeMap<i32, i64>,
    /// When trains came and went within the last day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<Passage>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedCar {
    pub id: i32,
    #[serde(rename = "Type")]
    pub icon: String,
    pub is_turned: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_loaded: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedTrain {
    pub id: i32,
    pub cars: Vec<SavedCar>,
    pub steps: Vec<TrainStep>,
    pub front: f32,
    pub is_reversed: bool,
    pub speed: f32,
    /// How much the brakes slow it down, in m/s².
    #[serde(default)]
    pub brakes: f32,
    pub driven: f32,
    pub driving_time: f32,
    pub notice: Option<String>,
    pub line_speed: i32,
    pub section_speed: i32,
    pub is_on_sight: bool,
    pub may_section_rise: bool,
    /// Speeds that hold until the train has passed a place, which is metres ahead of its leading end.
    pub limits: Vec<SavedLimit>,
    pub trip: Option<SavedTrip>,
    /// Where it goes after that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orders: Vec<Order>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Run>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_spare: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedLimit {
    pub speed: i32,
    pub end: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SavedTrip {
    pub destination: Destination,
    /// Left out if it is the usual one for the destination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<TripKind>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_shunting: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_outside: bool,
    pub path: Vec<TrackTravel>,
    pub stop: f32,
    pub problem: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gives_way: bool,
    pub is_started: bool,
    pub is_cancelled: bool,
    pub may_call_on_at: Option<i32>,
    pub called_on_at: Option<i32>,
    /// Their numbers in the list of all routes.
    pub routes: Vec<usize>,
    pub until_dispatch: f32,
}

/// The signal that can stop a train next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NextSignal {
    pub signal: TrackSignal,
    /// Metres to it.
    pub distance: f32,
}

/// A place on the track with the way something there faces.
pub(super) struct Place {
    pub point: Vec2,
    pub heading: f32,
    pub segment_id: i32,
}

// A little air between buffers, and less than the least distance between tracks.
const LEAST_GAP: f32 = 0.05;
const SIDE_CLEARANCE: f32 = 3.0;
const LONGEST_TICK: f32 = 0.1;
/// The same while no train is under way.
const IDLE_TICK: f32 = 1.0;

/// All trains. Puts them on the track, keeps them there when it is edited and reports what they occupy.
///
/// It owns the interlocking and through it the track: whatever changes there goes through here.
pub struct Fleet {
    control: Interlocking,
    trains: BTreeMap<i32, Train>,
    pub(super) categories: Categories,
    pub(super) timetables: BTreeMap<i32, Timetable>,
    /// The last turn of each timetable for which a train has appeared beyond the map.
    pub(super) appeared: BTreeMap<i32, i64>,
    /// The stops that trains have made, by their timetable and its turn.
    pub(super) passages: BTreeMap<(i32, i64), Vec<PassedStop>>,
    time: GameTime,
    next_id: i32,
    next_car: i32,
    revision: u64,
    recouplings: u64,
}

impl Default for Fleet {
    fn default() -> Self {
        Self::new(TrackNetwork::new())
    }
}

impl Fleet {
    pub fn new(network: TrackNetwork) -> Self {
        Self {
            control: Interlocking::new(network),
            trains: BTreeMap::new(),
            categories: Categories::default(),
            timetables: BTreeMap::new(),
            appeared: BTreeMap::new(),
            passages: BTreeMap::new(),
            time: GameTime::default(),
            next_id: 1,
            next_car: 1,
            revision: 0,
            recouplings: 0,
        }
    }

    pub fn trains(&self) -> &BTreeMap<i32, Train> {
        &self.trains
    }

    pub fn train(&self, id: i32) -> &Train {
        &self.trains[&id]
    }

    pub fn control(&self) -> &Interlocking {
        &self.control
    }

    /// For setting routes and marking track by hand.
    pub fn control_mut(&mut self) -> &mut Interlocking {
        &mut self.control
    }

    pub fn network(&self) -> &TrackNetwork {
        self.control.network()
    }

    pub fn time(&self) -> GameTime {
        self.time
    }

    pub fn set_time(&mut self, time: GameTime) {
        self.time = time;
    }

    /// Goes up whenever trains are added, taken away or put elsewhere, other than by driving.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// How many times trains were joined or divided.
    pub fn recouplings(&self) -> u64 {
        self.recouplings
    }

    /// Changes the track, and then the routes and trains on it.
    pub fn edit<T>(&mut self, edit: impl FnOnce(&mut TrackNetwork) -> T) -> T {
        let before = self.network().revision();
        let result = self.control.edit(edit);
        if self.network().revision() != before {
            self.follow_edit();
        }
        result
    }

    /// Names a station or a stop, also one that has no platform or building.
    pub fn name_station(&mut self, id: i32, name: &str) {
        if self.network().stations().contains_key(&id) {
            return self.edit(|network| network.rename_station(id, name));
        }
        let Some(station) = self.control.station(id) else { return };
        let Some(first) = station.segments.first() else { return };
        let (network, name) = (self.network(), name.trim());
        let is_elsewhere = |named: &&NamedPlace| {
            network.find(named.place, 3.0).is_none_or(|track| !station.segments.contains(&track.segment_id))
        };
        let mut names: Vec<NamedPlace> = network.station_names().iter().filter(is_elsewhere).cloned().collect();
        if !name.is_empty() {
            let curve = network.curve(*first);
            names.push(NamedPlace { name: name.to_owned(), place: curve.point_at(curve.length / 2.0) });
        }
        self.edit(|network| network.set_station_names(names));
    }

    pub fn save(&self) -> SavedFleet {
        let index_of = |id| self.control.routes().iter().position(|r| r.id == id);
        let saved_trip = |trip: &Trip| SavedTrip {
            destination: trip.destination.clone(),
            kind: Some(trip.kind).filter(|kind| *kind != known_kind(&trip.destination)),
            is_shunting: trip.is_shunting,
            is_outside: trip.is_outside,
            path: trip.path.clone(),
            stop: trip.stop,
            problem: trip.problem.clone(),
            gives_way: trip.gives_way,
            is_started: trip.is_started,
            is_cancelled: trip.is_cancelled,
            may_call_on_at: trip.may_call_on_at,
            called_on_at: trip.called_on_at,
            routes: trip.routes.iter().filter_map(|id| index_of(*id)).collect(),
            until_dispatch: trip.until_dispatch,
        };
        let saved_car = |c: &Car| SavedCar {
            id: c.id,
            icon: c.vehicle.icon.into(),
            is_turned: c.is_turned,
            is_loaded: c.is_loaded,
        };
        let saved = |t: &Train| SavedTrain {
            id: t.id,
            cars: t.cars.iter().map(saved_car).collect(),
            steps: t.steps.clone(),
            front: t.front,
            is_reversed: t.is_reversed,
            speed: t.speed,
            brakes: t.brakes,
            driven: t.driven,
            driving_time: t.driving_time,
            notice: t.notice.clone(),
            line_speed: t.line_speed,
            section_speed: t.section_speed,
            is_on_sight: t.is_on_sight,
            may_section_rise: t.may_section_rise,
            limits: t.switches.iter().map(|s| SavedLimit { speed: s.speed, end: s.end }).collect(),
            trip: t.trip.as_ref().map(saved_trip),
            orders: t.orders.clone(),
            category: t.category,
            run: t.run.clone(),
            is_spare: t.is_spare,
        };
        SavedFleet {
            trains: self.trains.values().map(saved).collect(),
            next_id: self.next_id,
            next_car: self.next_car,
            categories: Some(&self.categories).filter(|list| **list != Categories::default()).cloned(),
            time: Some(self.time).filter(|time| *time != GameTime::default()),
            timetables: self.timetables.values().cloned().collect(),
            appeared: self.appeared.clone(),
            passages: self
                .passages
                .iter()
                .map(|(&(timetable, turn), stops)| Passage { timetable, turn, stops: stops.clone() })
                .collect(),
        }
    }

    /// Takes all trains off, before the network is replaced.
    pub(crate) fn clear(&mut self) {
        self.trains.clear();
        self.control.clear();
        self.report();
    }

    /// Puts trains back where they were. The network and the interlocking have to be loaded already.
    pub(crate) fn load(&mut self, saved: SavedFleet) {
        self.trains.clear();
        self.categories = saved.categories.unwrap_or_default();
        self.time = saved.time.unwrap_or_default();
        self.timetables = saved.timetables.into_iter().map(|timetable| (timetable.id, timetable)).collect();
        self.appeared = saved.appeared;
        self.passages = saved.passages.into_iter().map(|own| ((own.timetable, own.turn), own.stops)).collect();
        for known in saved.trains {
            let car = |c: SavedCar| Car {
                id: c.id,
                vehicle: vehicle_named(&c.icon).expect("saved games are checked before they are loaded"),
                is_turned: c.is_turned,
                is_loaded: c.is_loaded,
            };
            let trip = known.trip.map(|trip| Trip {
                is_shunting: trip.is_shunting,
                is_outside: trip.is_outside,
                problem: trip.problem,
                gives_way: trip.gives_way,
                is_started: trip.is_started,
                is_cancelled: trip.is_cancelled,
                may_call_on_at: trip.may_call_on_at,
                called_on_at: trip.called_on_at,
                routes: trip.routes.iter().map(|i| self.control.routes()[*i].id).collect(),
                until_dispatch: trip.until_dispatch,
                ..Trip::new(
                    trip.destination.clone(),
                    trip.kind.unwrap_or(known_kind(&trip.destination)),
                    trip.path,
                    trip.stop,
                )
            });
            let mut train = Train::new(known.id, known.cars.into_iter().map(car).collect());
            train.steps = known.steps;
            train.front = known.front;
            train.is_reversed = known.is_reversed;
            train.speed = known.speed;
            train.driven = known.driven;
            train.driving_time = known.driving_time;
            train.brakes = known.brakes;
            train.notice = known.notice;
            train.line_speed = known.line_speed;
            train.section_speed = known.section_speed;
            train.is_on_sight = known.is_on_sight;
            train.may_section_rise = known.may_section_rise;
            train.switches = known.limits.iter().map(|l| SwitchLimit { speed: l.speed, end: l.end }).collect();
            train.trip = trip;
            train.orders = known.orders;
            train.is_spare = known.is_spare;
            train.run = known.run.filter(|run| self.timetables.contains_key(&run.timetable));
            train.category = known.category.filter(|id| self.categories.get(*id).is_some());
            self.trains.insert(train.id, train);
        }
        (self.next_id, self.next_car) = (saved.next_id, saved.next_car);
        self.report();
        for id in self.trains.keys().copied().collect::<Vec<_>>() {
            self.plan_legs(id);
        }
    }

    /// Why this train cannot be put here, with its middle at the position, or none if it can.
    pub fn find_problem(&self, position: TrackPosition, vehicles: &[Vehicle]) -> Option<&'static str> {
        if vehicles.is_empty() {
            return Some("Vlak nemá žádná vozidla");
        }
        let Some(train) = self.assemble(0, position, true, vehicles) else {
            return Some("Sem se vlak nevejde");
        };
        let network = self.network();
        let is_plain = |pair: &[TrainStep]| {
            network.continuations(pair[0].travel).len() == 1
                && network.continuations(pair[1].travel.reversed()).len() == 1
        };
        if !train.steps.windows(2).all(is_plain) {
            return Some("Na výhybku vlak postavit nejde");
        }
        let stances = self.stances_of(&train);
        let ends = network.dead_ends();
        for i in [0, vehicles.len() - 1] {
            let reach = vehicles[i].length / 2.0 + BUFFER_STOP_REACH;
            if ends.iter().any(|e| e.node.position.distance(stances[i].middle()) < reach) {
                return Some("Moc blízko zarážedla");
            }
        }
        let others: Vec<(Vec2, f32)> = self
            .trains
            .values()
            .flat_map(|t| self.stances_of(t).into_iter().zip(t.vehicles()).map(|(s, v)| (s.middle(), v.length)))
            .collect();
        for (stance, vehicle) in stances.iter().zip(vehicles) {
            let ahead = normalized(stance.front - stance.rear);
            let is_in_way = |(middle, length): &(Vec2, f32)| {
                let offset = *middle - stance.middle();
                offset.dot(ahead).abs() < (length + vehicle.length) / 2.0 + LEAST_GAP
                    && offset.perp_dot(ahead).abs() < SIDE_CLEARANCE
            };
            if others.iter().any(is_in_way) {
                return Some("Tady už vlak stojí");
            }
        }
        None
    }

    /// Puts a train on the track with its middle at the position, facing along the segment if forward.
    /// Returns its number, or why it cannot be put there.
    pub fn place(&mut self, position: TrackPosition, forward: bool, vehicles: &[Vehicle]) -> Result<i32, &'static str> {
        if let Some(problem) = self.find_problem(position, vehicles) {
            return Err(problem);
        }
        let mut train = self.assemble(self.next_id, position, forward, vehicles).ok_or("Sem se vlak nevejde")?;
        self.next_id += 1;
        for car in &mut train.cars {
            car.id = self.next_car;
            self.next_car += 1;
        }
        self.settle(&mut train);
        let id = train.id;
        self.trains.insert(id, train);
        self.report();
        Ok(id)
    }

    pub fn remove(&mut self, id: i32) {
        if let Some(mut train) = self.trains.remove(&id) {
            end_trip(&mut self.control, &mut train, None);
            self.abandon(id);
            self.report();
        }
    }

    /// Loads a wagon of a standing train, given by its number, or all that can be, or else empties them.
    /// Returns why it cannot be done.
    pub fn set_loaded(&mut self, id: i32, car: Option<i32>, is_loaded: bool) -> Result<(), &'static str> {
        let train = &self.trains[&id];
        if let Some(problem) = find_loading_problem(train) {
            return Err(problem);
        }
        let mut cars = train.cars.clone();
        let chosen = cars.iter_mut().filter(|c| c.vehicle.load.is_some() && car.is_none_or(|number| number == c.id));
        chosen.for_each(|car| car.is_loaded = is_loaded);
        self.train_mut(id).set_cars(cars);
        self.revision += 1;
        Ok(())
    }

    /// Divides a standing train before the vehicle with this index. The part with a locomotive
    /// stays the train it was; if both or neither have one, the first part does. Returns the other one's number,
    /// or why it cannot be done.
    pub fn uncouple(&mut self, id: i32, before: usize) -> Result<i32, &'static str> {
        let train = &self.trains[&id];
        if let Some(problem) = find_uncoupling_problem(train) {
            return Err(problem);
        }
        assert!(before > 0 && before < train.cars.len(), "there is a vehicle on both sides");
        if train.cars[before - 1].is_joined_to(&train.cars[before]) {
            return Err("Jednotku rozpojit nejde");
        }
        self.abandon(id);
        let mut train = self.trains.remove(&id).expect("it was there a moment ago");
        let first = train.cars[..before].to_vec();
        let second = train.cars[before..].to_vec();
        let is_powered = |cars: &[Car]| cars.iter().any(|c| c.vehicle.is_powered());
        let keeps_first = is_powered(&first) || !is_powered(&second);
        let (kept, given) = if keeps_first { (first, second) } else { (second, first) };
        let mut other = Train::new(self.next_id, given);
        self.next_id += 1;
        other.steps = train.steps.clone();
        (other.front, other.is_reversed) = (train.front, train.is_reversed);
        train.set_cars(kept);

        // The part at the leading end stays where it is; the other one ends where that begins.
        let is_leading = keeps_first != train.is_reversed;
        let (leading, trailing) = if is_leading { (&mut train, &mut other) } else { (&mut other, &mut train) };
        trailing.front -= leading.length();
        while trailing.front <= 0.0 && trailing.steps.len() > 1 {
            trailing.steps.pop();
            trailing.front += self.length_of(trailing.head());
        }
        self.trim_tail(leading);
        let other_id = other.id;
        for mut part in [train, other] {
            self.settle(&mut part);
            part.notice = None;
            self.trains.insert(part.id, part);
        }
        self.report();
        self.recouplings += 1;
        Ok(other_id)
    }

    /// Takes the locomotive off a standing train, before the vehicle with this index or up to it. The coaches stay the train it
    /// was. Returns the locomotive's number, or why it cannot be done.
    pub(super) fn take_engine_off(&mut self, id: i32, before: usize) -> Result<i32, &'static str> {
        let other = self.uncouple(id, before)?;
        let mut parts = [id, other].map(|part| self.trains.remove(&part).expect("they were parted a moment ago"));
        let [engine, coaches] = &mut parts;
        (engine.id, coaches.id) = (other, id);
        (coaches.run, coaches.category) = (engine.run.take(), engine.category.take());
        engine.is_spare = true;
        self.trains.extend(parts.map(|part| (part.id, part)));
        self.report();
        Ok(other)
    }

    /// A trip to the nearer end of a standing train, or why the two cannot be joined.
    pub fn plan_coupling(&self, id: i32, other_id: i32) -> TripPlan {
        self.plan_coupling_from(&self.trains[&id], &HashSet::new(), other_id)
    }

    /// Where a train stops to be coupled to either end of a standing one.
    pub(super) fn ends_of(&self, id: i32) -> Destination {
        let Some(other) = self.trains.get(&id) else {
            return Destination { couple_to: Some(id), ..Destination::default() };
        };
        let first = self.network().curve(other.rear().segment_id);
        let tail = other.rear().along(first.length, self.tail_of(other));
        Destination {
            stops: vec![
                StopPoint { travel: other.head().reversed(), point: self.leading_end_of(other) },
                StopPoint { travel: other.rear(), point: first.point_at(tail) },
            ],
            couple_to: Some(id),
            ..Destination::default()
        }
    }

    pub(super) fn plan_coupling_from(&self, train: &Train, used: &HashSet<i32>, other_id: i32) -> TripPlan {
        self.plan_coupling_to(train, used, other_id, self.ends_of(other_id))
    }

    /// The same for one that has been told which end to go to.
    pub(super) fn plan_coupling_again(
        &self,
        train: &Train,
        used: &HashSet<i32>,
        other_id: i32,
        known: &Destination,
    ) -> TripPlan {
        let mut destination = self.ends_of(other_id);
        if let [end] = known.stops[..]
            && destination.stops.iter().any(|stop| stop.travel == end.travel)
        {
            destination.stops.retain(|stop| stop.travel == end.travel);
        }
        self.plan_coupling_to(train, used, other_id, destination)
    }

    fn plan_coupling_to(
        &self,
        train: &Train,
        used: &HashSet<i32>,
        other_id: i32,
        destination: Destination,
    ) -> TripPlan {
        let Some(other) = self.trains.get(&other_id) else {
            return TripPlan::refused(destination, "Vozy už tam nestojí".into());
        };
        let problem = if train.id == other_id {
            "Vlak nejde zapřáhnout sám za sebe".into()
        } else if other.speed > 0.0 || other.trip.is_some() {
            format!("{} musí stát bez naplánované cesty", self.name_of(other))
        } else {
            return self.plan_from(train, used, &destination, None);
        };
        TripPlan::refused(destination, problem)
    }

    /// Joins a train to the one whose end it has reached. The one that came keeps its number, unless it is the locomotive that
    /// coaches with a timetable have waited for.
    fn couple(&mut self, id: i32, other_id: i32) {
        let mut train = self.trains.remove(&id).expect("it has just arrived");
        let other = self.trains.remove(&other_id).expect("trips to trains that are gone are abandoned");
        let contact = train.head();
        let is_along = other.rear() == contact || self.network().continuations(contact).contains(&other.rear());
        let mut steps = other.steps.clone();
        let mut front = other.front;
        if !is_along {
            steps.reverse();
            for step in &mut steps {
                step.travel = step.travel.reversed();
            }
            front = self.length_of(other.rear()) - self.tail_of(&other);
        }
        let mut cars = from_front(&other, is_along);
        cars.extend(from_front(&train, true));
        if train.is_reversed {
            cars.reverse();
        }

        steps.retain(|s| !train.steps.iter().any(|own| own.travel == s.travel));
        train.steps.extend(steps);
        train.front = front;
        let is_reversed = train.is_reversed;
        train.set_cars(
            cars.into_iter().map(|(car, faces_ahead)| Car { is_turned: faces_ahead == is_reversed, ..car }).collect(),
        );
        self.trim_tail(&mut train);
        self.settle(&mut train);
        train.is_spare = false;
        let takes_over = train.run.is_none() && other.run.is_some() && !other.is_powered();
        if takes_over {
            (train.id, train.run, train.category) = (other_id, other.run, other.category);
            if let Some(run) = &mut train.run {
                run.again_at = self.time.seconds() + WORK;
            }
        }
        self.trains.insert(train.id, train);
        self.abandon(other_id);
        self.report();
        self.recouplings += 1;
        if takes_over {
            self.plan_legs(other_id);
        }
    }

    /// Ends the trips of trains that were to be coupled to this one.
    fn abandon(&mut self, target: i32) {
        let is_coming = |trip: &Trip| !trip.is_cancelled && trip.destination.couple_to == Some(target);
        let coming: Vec<i32> =
            self.trains.values().filter(|t| t.trip.as_ref().is_some_and(is_coming)).map(|t| t.id).collect();
        for id in coming {
            self.stop(id);
            if let Some(trip) = &mut self.train_mut(id).trip {
                trip.problem = Some("Vozy už tam nestojí".into());
            }
        }
    }

    /// Where each vehicle would stand, in the order of the train, or none if the track is too short.
    pub fn stances_at(&self, position: TrackPosition, forward: bool, vehicles: &[Vehicle]) -> Option<Vec<Stance>> {
        self.assemble(0, position, forward, vehicles).map(|train| self.stances_of(&train))
    }

    /// Where each vehicle stands, in the order of the train.
    pub fn stances_of(&self, train: &Train) -> Vec<Stance> {
        let mut before = 0.0;
        let stance = |vehicle: Vehicle| {
            let (middle, pivot) = (before + vehicle.length / 2.0, vehicle.pivot_spacing / 2.0);
            before += vehicle.length;
            let (front, rear) = (self.place_at(train, middle - pivot), self.place_at(train, middle + pivot));
            Stance {
                front: front.point,
                front_heading: front.heading,
                rear: rear.point,
                rear_heading: rear.heading,
                segment_id: self.place_at(train, middle).segment_id,
            }
        };
        train.vehicles().map(stance).collect()
    }

    /// Whether there is any train on these segments.
    pub fn is_any_on(&self, segment_ids: &[i32]) -> bool {
        self.trains.values().any(|t| t.segments().any(|id| segment_ids.contains(&id)))
    }

    /// The train whose outline is at a point, give or take a margin.
    pub fn find(&self, point: Vec2, margin: f32) -> Option<&Train> {
        self.trains.values().find(|train| {
            self.stances_of(train).iter().zip(train.vehicles()).any(|(stance, vehicle)| {
                let ahead = normalized(stance.front - stance.rear);
                let offset = point - stance.middle();
                offset.dot(ahead).abs() < vehicle.length / 2.0 + margin && offset.perp_dot(ahead).abs() < 1.5 + margin
            })
        })
    }

    /// The way a train would take, without sending it there.
    pub fn plan_trip(&self, id: i32, destination: &Destination) -> TripPlan {
        self.plan_for(&self.trains[&id], destination, None)
    }

    /// The same for a trip of a kind the player has chosen.
    pub fn plan_trip_as(&self, id: i32, destination: &Destination, kind: TripKind) -> TripPlan {
        self.plan_for(&self.trains[&id], destination, Some(kind))
    }

    pub fn send(&mut self, id: i32, destination: &Destination) -> TripPlan {
        let plan = self.plan_trip(id, destination);
        self.follow_plan(id, plan)
    }

    pub fn send_as(&mut self, id: i32, destination: &Destination, kind: TripKind) -> TripPlan {
        let plan = self.plan_trip_as(id, destination, kind);
        self.follow_plan(id, plan)
    }

    fn follow_plan(&mut self, id: i32, plan: TripPlan) -> TripPlan {
        if plan.is_valid() {
            let train = self.train_mut(id);
            train.orders.clear();
            train.is_spare = false;
            self.set_out(id, &plan);
            self.put_aside(id);
        }
        plan
    }

    /// Starts a trip that has been planned.
    pub(super) fn set_out(&mut self, id: i32, plan: &TripPlan) {
        self.end(id, None);
        self.abandon(id);
        let mut train = self.trains.remove(&id).expect("a trip was planned for it");
        if plan.reverses {
            self.reverse(&mut train);
        }
        train.trip = Some(Trip::new(plan.destination.clone(), plan.kind, plan.path.clone(), plan.stop));
        self.trains.insert(id, train);
    }

    /// Lets a train go on sight onto the taken track behind the signal before it.
    pub fn call_on(&mut self, id: i32) {
        if let Some(trip) = self.train_mut(id).trip.as_mut().filter(|trip| trip.may_call_on()) {
            trip.called_on_at = trip.may_call_on_at.take();
            trip.until_dispatch = 0.0;
        }
    }

    /// Makes a train brake and forget its destination.
    pub fn stop(&mut self, id: i32) {
        let train = self.train_mut(id);
        let Some(trip) = &mut train.trip else {
            return;
        };
        trip.is_cancelled = true;
        train.orders.clear();
        let is_standing = train.speed == 0.0;
        self.put_aside(id);
        if is_standing {
            self.end(id, None);
        }
    }

    pub(super) fn end(&mut self, id: i32, notice: Option<String>) {
        if let Some(train) = self.trains.get_mut(&id) {
            end_trip(&mut self.control, train, notice);
        }
    }

    /// Why a signal must not be put to stop now, or none if it may: a train is coming that could
    /// not brake before it any more (SŽ D1, article 82).
    pub fn find_stopping_problem(&self, signal_id: i32) -> Option<String> {
        self.trains.values().filter(|t| t.speed != 0.0).find_map(|train| {
            let path = &train.trip.as_ref()?.path;
            let mut distance = -train.front;
            for travel in &path[..path.len() - 1] {
                distance += self.length_of(*travel);
                if self.network().signal_at_end(*travel).is_some_and(|s| s.id == signal_id)
                    && distance - self.stop_before(*travel, train.length()) < train.braking_distance()
                {
                    return Some(format!("{} už by před ním nestihl zastavit", self.name_of(train)));
                }
            }
            None
        })
    }

    /// Whether a locomotive of the train has a wire it can use, or needs none.
    pub fn has_power(&self, train: &Train) -> bool {
        self.available(train).power > 0.0
    }

    /// The wire these vehicles would need to go from a place where they have none, or none if they can.
    pub fn find_missing_supply(&self, place: TrackPosition, vehicles: &[Vehicle]) -> Option<String> {
        let catenary = self.network().segment(place.segment_id).equipment.catenary;
        if vehicles.iter().any(|v| v.works_under(catenary)) {
            return None;
        }
        super::power_supply::need_of(vehicles.iter().copied())
    }

    /// Metres left to the destination.
    pub fn distance_left(&self, train: &Train) -> f32 {
        train.trip.as_ref().map_or(0.0, |trip| self.left_of(train, trip))
    }

    fn left_of(&self, train: &Train, trip: &Trip) -> f32 {
        let before = &trip.path[..trip.path.len() - 1];
        (sum(before.iter().map(|t| self.length_of(*t))) + trip.stop - train.front).max(0.0)
    }

    /// The signal that can stop the train next, or none if there is none.
    pub fn next_signal(&self, train: &Train) -> Option<NextSignal> {
        let path = self.path_of(train);
        let shunting = train.trip.as_ref().and_then(|trip| self.shunting_part(trip));
        let mut travel = path[0];
        let mut seen = HashSet::new();
        let mut distance = -train.front;
        let mut i = 1;
        while seen.insert(travel) {
            distance += self.length_of(travel);
            if let Some(signal) = self.network().signal_at_end(travel).filter(|s| stops(s, i, shunting)) {
                return Some(NextSignal { signal: *signal, distance });
            }
            travel = path.get(i).copied().or_else(|| self.control.next_on(travel))?;
            i += 1;
        }
        None
    }

    /// A place on the train's way, metres before its leading end, or where its way ends, and the heading there.
    pub fn place_ahead(&self, train: &Train, metres: f32) -> (Vec2, f32) {
        let path = self.path_of(train);
        let mut along = train.front + metres;
        let mut i = 0;
        while i + 1 < path.len() && along > self.length_of(path[i]) {
            along -= self.length_of(path[i]);
            i += 1;
        }
        let curve = self.network().curve(path[i].segment_id);
        let at = path[i].along(curve.length, along.min(curve.length));
        (curve.point_at(at), curve.heading_at(at) + if path[i].forward { 0.0 } else { PI })
    }

    /// The way of its trip, or only the segment under its leading end.
    fn path_of(&self, train: &Train) -> Vec<TrackTravel> {
        train.trip.as_ref().map_or_else(|| vec![train.head()], |trip| trip.path.clone())
    }

    /// Lets time pass. Returns the trains that have moved.
    pub fn advance(&mut self, mut seconds: f32) -> BTreeSet<i32> {
        let mut moved = BTreeSet::new();
        while seconds > 0.0 {
            let is_idle = self.trains.values().all(|train| train.trip.is_none());
            let tick = seconds.min(if is_idle { IDLE_TICK } else { LONGEST_TICK });
            seconds -= tick;
            let is_next_second = self.time.pass(tick);
            self.control.pass_time(tick);
            for id in self.in_order() {
                if self.advance_one(id, tick) {
                    moved.insert(id);
                }
            }
            if is_next_second {
                self.follow_timetables();
            }
        }
        moved.retain(|id| self.trains.contains_key(id));
        for id in &moved {
            let nose = self.leading_end_of(&self.trains[id]);
            self.train_mut(*id).nose = nose;
        }
        moved
    }

    /// All trains, those that go first before the others.
    pub(super) fn in_order(&self) -> Vec<i32> {
        let is_shunting = |train: &Train| train.trip.as_ref().is_some_and(|trip| trip.is_shunting);
        let mut trains: Vec<&Train> = self.trains.values().collect();
        trains.sort_by_cached_key(|train| self.importance(train, is_shunting(train)));
        trains.into_iter().map(|train| train.id).collect()
    }

    /// Whether the train has moved. It may be gone, if another one was joined to it a moment ago.
    fn advance_one(&mut self, id: i32, tick: f32) -> bool {
        if self.trains.get(&id).is_none_or(|t| t.trip.is_none()) {
            return false;
        }
        let mut train = self.trains.remove(&id).expect("it is there");
        let mut trip = train.trip.take().expect("it has a trip");

        self.dispatch(&train, &mut trip, tick);
        let mut entered = Vec::new();
        let before = train.steps.len();
        let progress = self.drive(&mut train, &mut trip, tick, &mut entered);
        if !entered.is_empty() || train.steps.len() != before {
            let standing: Vec<i32> = self.trains.values().chain([&train]).flat_map(Train::segments).collect();
            self.control.move_train(&entered, standing);
        }
        if progress != Progress::Standing {
            self.control.set_fouled(id, self.fouled_by(&train));
            if train.speed == 0.0 {
                self.control.note_stop(train.steps.iter().map(|step| step.travel.segment_id));
            }
        }

        let has_arrived = progress == Progress::Arrived;
        let target = trip.destination.couple_to.filter(|_| has_arrived);
        let is_there = has_arrived && target.is_none() && self.left_of(&train, &trip) <= 1.0;
        let notice = if target.is_some() {
            Some("Zapřaženo".into())
        } else if has_arrived && self.left_of(&train, &trip) > 1.0 {
            Some("Dojel ke stojícím vozům".into())
        } else if has_arrived {
            Some(self.arrival_notice(&trip.destination))
        } else {
            trip.problem.clone()
        };
        let is_over = has_arrived || (trip.is_cancelled && train.speed == 0.0);
        train.trip = Some(trip);
        self.trains.insert(id, train);
        if is_over {
            self.end(id, notice);
            if is_there {
                self.go_on(id);
            } else {
                self.train_mut(id).orders.clear();
            }
            self.note_end(id, is_there);
        }
        if let Some(target) = target {
            self.couple(id, target);
        }
        progress != Progress::Standing
    }

    fn arrival_notice(&self, destination: &Destination) -> String {
        let Some(number) = destination.platform_number else {
            return "V cíli".into();
        };
        let station = destination.station_id.and_then(|id| self.network().stations().get(&id));
        let name = station.map_or(String::new(), |s| format!(", {}", s.name));
        format!("Stojí u nástupiště {number}{name}")
    }

    pub(super) fn length_of(&self, travel: TrackTravel) -> f32 {
        self.network().length_of(travel)
    }

    /// The nearest other train beyond a point on a segment, and metres to it from where the segment begins in the
    /// direction of travel. None if there is none.
    pub(super) fn find_train_on(&self, travel: TrackTravel, beyond: f32, except: i32) -> Option<(&Train, f32)> {
        let mut nearest: Option<(&Train, f32)> = None;
        for train in self.trains.values().filter(|t| t.id != except) {
            for (i, step) in train.steps.iter().enumerate().filter(|(_, s)| s.travel.segment_id == travel.segment_id) {
                let length = self.length_of(travel);
                let mut from = if i == 0 { self.tail_of(train) } else { 0.0 };
                let mut to = if i == train.steps.len() - 1 { train.front } else { length };
                if step.travel.forward != travel.forward {
                    (from, to) = (length - to, length - from);
                }
                if to > beyond && nearest.is_none_or(|(_, at)| from < at) {
                    nearest = Some((train, from.max(beyond)));
                }
            }
        }
        nearest
    }

    /// Metres from the start of the first step to the train's end.
    pub(super) fn tail_of(&self, train: &Train) -> f32 {
        let before = &train.steps[..train.steps.len() - 1];
        train.front + sum(before.iter().map(|s| self.length_of(s.travel))) - train.length()
    }

    fn leading_end_of(&self, train: &Train) -> Vec2 {
        let curve = self.network().curve(train.head().segment_id);
        curve.point_at(train.head().along(curve.length, train.front))
    }

    /// Forgets track the train has left.
    pub(super) fn trim_tail(&self, train: &mut Train) {
        while train.steps.len() > 1 && self.tail_of(train) >= self.length_of(train.rear()) {
            train.steps.remove(0);
        }
    }

    /// A place under the train, metres behind the first vehicle's outer end, and the way that vehicle faces.
    pub(super) fn place_at(&self, train: &Train, metres: f32) -> Place {
        let mut along = train.front - if train.is_reversed { train.length() - metres } else { metres };
        let mut step = train.steps.len() - 1;
        while along < 0.0 && step > 0 {
            step -= 1;
            along += self.length_of(train.steps[step].travel);
        }
        let travel = train.steps[step].travel;
        let curve = self.network().curve(travel.segment_id);
        let at = travel.along(curve.length, along);
        let turned = if travel.forward != train.is_reversed { 0.0 } else { PI };
        Place { point: curve.point_at(at), heading: curve.heading_at(at) + turned, segment_id: travel.segment_id }
    }

    /// A train as it would stand somewhere, without putting it there.
    pub(super) fn stand(&self, middle: TrackPosition, vehicles: &[Vehicle]) -> Option<Train> {
        self.assemble(0, middle, true, vehicles)
    }

    /// Lays a train out along the track as the switches lie. None if the track ends under it.
    fn assemble(&self, id: i32, middle: TrackPosition, forward: bool, vehicles: &[Vehicle]) -> Option<Train> {
        let cars = vehicles.iter().map(|vehicle| Car::new(vehicle)).collect();
        let mut train = Train::new(id, cars);
        let travel = TrackTravel::new(middle.segment_id, forward);
        train.steps.push(TrainStep { travel, limit: 0 });

        let along = travel.along(self.length_of(travel), middle.distance);
        let mut behind = along - train.length() / 2.0;
        train.front = along + train.length() / 2.0;
        while train.front > self.length_of(train.head()) {
            let next = self.control.next_on(train.head()).filter(|next| !train.is_on(next.segment_id))?;
            train.front -= self.length_of(train.head());
            train.steps.push(TrainStep { travel: next, limit: 0 });
        }
        while behind < 0.0 {
            let previous =
                self.control.next_on(train.rear().reversed()).filter(|back| !train.is_on(back.segment_id))?;
            train.steps.insert(0, TrainStep { travel: previous.reversed(), limit: 0 });
            behind += self.length_of(previous);
        }
        Some(train)
    }

    fn follow_edit(&mut self) {
        if self.trains.is_empty() {
            return;
        }
        for id in self.trains.keys().copied().collect::<Vec<_>>() {
            let mut train = self.trains.remove(&id).expect("only this one is taken out");
            if !self.relocate(&mut train) {
                end_trip(&mut self.control, &mut train, None);
                train.orders.clear();
                continue;
            }
            // Its way may be another one now.
            if let Some(run) = &mut train.run {
                run.ahead.clear();
            }
            if let Some(mut trip) = train.trip.take() {
                self.repair(&train, &mut trip);
                train.trip = Some(trip);
            }
            self.trains.insert(id, train);
        }
        self.report();
    }

    /// Moves a train onto the segments its track now consists of. False if there is none.
    fn relocate(&self, train: &mut Train) -> bool {
        if train.segments().all(|id| self.network().has_segment(id)) {
            return true;
        }
        let mut steps: Vec<TrainStep> = Vec::new();
        for step in &train.steps {
            let parts = self.control.current(step.travel);
            if parts.is_empty() {
                return false;
            }
            for travel in parts {
                if !steps.iter().any(|s| s.travel == travel) {
                    steps.push(TrainStep { travel, ..*step });
                }
            }
        }
        // From the leading end back, as a long train may bend round to where it began.
        let first = steps.len().saturating_sub(self.control.current(train.head()).len());
        for i in first..steps.len() {
            let travel = steps[i].travel;
            let curve = self.network().curve(travel.segment_id);
            let at = curve.closest_distance(train.nose);
            if curve.point_at(at).distance(train.nose) > 0.1 {
                continue;
            }
            steps.truncate(i + 1);
            train.steps = steps;
            train.front = travel.along(curve.length, at);
            self.trim_tail(train);
            return self.tail_of(train) > -0.1;
        }
        false
    }

    fn report(&mut self) {
        let noses: Vec<Vec2> = self.trains.values().map(|t| self.leading_end_of(t)).collect();
        for (train, nose) in self.trains.values_mut().zip(noses) {
            train.nose = nose;
        }
        self.control.set_standing(self.trains.values().flat_map(Train::segments));
        self.control.clear_fouled();
        for (id, train) in &self.trains {
            let fouled = self.fouled_by(train);
            self.control.set_fouled(*id, fouled);
        }
        self.revision += 1;
    }

    /// What nothing can pass because the train stands on the other leg of a switch, too close to it.
    pub(super) fn fouled_by(&self, train: &Train) -> Vec<Fouled> {
        let mut fouled = Vec::new();
        for (i, step) in train.steps.iter().enumerate() {
            let behind = if i == 0 { self.tail_of(train).max(0.0) } else { 0.0 };
            let is_head = i == train.steps.len() - 1;
            let ahead = if is_head { (self.length_of(step.travel) - train.front).max(0.0) } else { 0.0 };
            self.control.add_fouled(step.travel, ahead, &mut fouled);
            self.control.add_fouled(step.travel.reversed(), behind, &mut fouled);
        }
        fouled
    }

    pub(super) fn trains_mut(&mut self) -> impl Iterator<Item = &mut Train> {
        self.trains.values_mut()
    }

    pub(super) fn train_mut(&mut self, id: i32) -> &mut Train {
        self.trains.get_mut(&id).expect("there is such a train")
    }
}

/// The kind of a trip in a saved game that does not tell it.
fn known_kind(destination: &Destination) -> TripKind {
    if destination.couple_to.is_some() { TripKind::Shunting } else { TripKind::Train }
}

/// Why a train cannot be divided now, or none if it can.
pub fn find_uncoupling_problem(train: &Train) -> Option<&'static str> {
    if train.cars.len() < 2 {
        Some("Vlak má jen jeden vůz")
    } else if train.speed > 0.0 || train.trip.is_some() {
        Some("Vlak musí stát bez naplánované cesty")
    } else {
        None
    }
}

/// Why the wagons of a train cannot be loaded or emptied now, or none if they can.
pub fn find_loading_problem(train: &Train) -> Option<&'static str> {
    if train.cars.iter().all(|car| car.vehicle.load.is_none()) {
        Some("Vlak nemá vozy na náklad")
    } else if train.speed > 0.0 {
        Some("Vlak musí stát")
    } else {
        None
    }
}

/// Its cars from the leading end back, with whether each vehicle faces the way the train goes.
fn from_front(train: &Train, is_along: bool) -> Vec<(Car, bool)> {
    let mut cars: Vec<(Car, bool)> =
        train.cars.iter().map(|c| (*c, (c.is_turned == train.is_reversed) == is_along)).collect();
    if train.is_reversed == is_along {
        cars.reverse();
    }
    cars
}
