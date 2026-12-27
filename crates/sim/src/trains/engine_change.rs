//! Lets trains change their locomotive in a station where their timetable wants another one. The one that brought the train goes
//! to a free track and waits there for a train that it can take on.

use super::timetable::{Call, Engine};
use super::{Car, Destination, Fleet, Order, StopPoint, Train, TripKind, TripPlan};
use crate::signals::TrackSignal;
use crate::stations::StationLayout;
use crate::tracks::TrackTravel;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};
use std::slice;

/// Seconds it takes to couple or uncouple a locomotive.
pub(super) const WORK: i64 = 60;
/// Seconds after which a locomotive that found no track to wait on looks for one again.
const AGAIN: i64 = 10;
/// Shunting keeps off the way of trains that leave in so many seconds.
const CLEAR_FOR: i64 = 180;
/// Seconds after which one that cannot go on looks for another way.
const PATIENCE: i64 = 30;
/// Metres past a switch at which a locomotive has cleared it.
const PAST: f32 = 1.0;
/// A track to wait on has to be so many metres longer than the locomotive.
const SPARE_TRACK: f32 = 20.0;
/// How often a locomotive turns round on its way.
const MOST_TURNS: usize = 2;
/// How many places to turn round at are tried each time, and how many tracks to wait on.
const MOST_PLACES: usize = 8;
const MOST_TRACKS: usize = 12;

/// The track that shunting has to keep off.
#[derive(Default)]
pub(super) struct Blocked {
    /// Where trains stand, and where those stop that are on their way.
    under: HashSet<i32>,
    /// Where one would meet a train head-on that goes there soon.
    oncoming: HashSet<TrackTravel>,
}

impl Blocked {
    pub(super) fn by_standing(under: HashSet<i32>) -> Self {
        Self { under, oncoming: HashSet::new() }
    }

    fn has(&self, travel: &TrackTravel) -> bool {
        self.under.contains(&travel.segment_id) || self.oncoming.contains(travel)
    }
}

/// Whether a train has the locomotive it is to have, and no other one.
pub(super) fn has_engine(train: &Train, engine: Engine) -> bool {
    let mut engines = train.vehicles().filter(|vehicle| vehicle.is_powered()).peekable();
    engines.peek().is_some() && engines.all(|vehicle| vehicle.icon == engine.icon())
}

/// The same train with another locomotive, to look for its ways. Coaches without one get one instead of the first of them.
pub(super) fn with_engine(train: &Train, engine: Engine) -> Train {
    let mut train = train.clone();
    let is_powered = train.is_powered();
    let changed = train.cars().iter().enumerate().map(|(i, car)| {
        let is_changed = if is_powered { car.vehicle.is_powered() } else { i == 0 };
        if is_changed { Car { vehicle: engine.vehicle(), ..*car } } else { *car }
    });
    let cars = changed.collect();
    train.set_cars(cars);
    train
}

/// The index of the vehicle before which a train is parted to take its locomotives off. None if they are not at one end.
fn joint(train: &Train) -> Option<usize> {
    let powered: Vec<bool> = train.vehicles().map(|vehicle| vehicle.is_powered()).collect();
    let (all, engines) = (powered.len(), powered.iter().filter(|is_powered| **is_powered).count());
    let is_whole = |part: &[bool]| part.iter().all(|is_powered| *is_powered);
    match engines {
        0 => None,
        _ if engines == all => None,
        _ if is_whole(&powered[..engines]) => Some(engines),
        _ if is_whole(&powered[all - engines..]) => Some(all - engines),
        _ => None,
    }
}

impl Fleet {
    /// Does the next thing there is to do for a train that stands in a station and is to go on with another locomotive.
    pub(super) fn change_engine(&mut self, id: i32, since: i64, engine: Engine, call: &Call, next: &Call) {
        let now = self.time().seconds();
        let train = self.train(id);
        if train.is_powered() {
            if now < since + WORK {
                return;
            }
            let parted = joint(train).ok_or("není na kraji vlaku").and_then(|before| self.take_engine_off(id, before));
            match parted {
                Ok(engine) => self.put_away(engine),
                Err(problem) => self.try_again(id, format!("Lokomotivu nejde vyměnit: {problem}")),
            }
            return;
        }
        let is_for_it = |to: &Destination| to.couple_to == Some(id);
        let is_coming = |other: &Train| {
            let trip = other.trip.as_ref().filter(|trip| !trip.is_cancelled);
            trip.is_some_and(|trip| is_for_it(&trip.destination))
                || other.orders.iter().any(|o| is_for_it(&o.destination))
        };
        if self.trains().values().any(is_coming) {
            return;
        }
        match self.engine_for(train, engine, call, next) {
            Some((other, plans)) => self.shunt(other, plans),
            None => self.try_again(id, format!("Čeká na lokomotivu {}", engine.vehicle().class)),
        }
    }

    /// The nearest locomotive that waits in the station, with its ways to the end of the coaches that is to lead.
    fn engine_for(&self, train: &Train, engine: Engine, call: &Call, next: &Call) -> Option<(i32, Vec<TripPlan>)> {
        let station = self.control().station(call.station)?;
        let whole = with_engine(train, engine);
        let way = self.find_way_to(&whole, next, None, 1, false).ok()?;
        let mut end = self.ends_of(train.id);
        // The first of its ends is the leading one.
        end.stops = vec![end.stops[usize::from(way.reverses)]];
        let is_waiting = |other: &&Train| {
            other.cars.len() == 1
                && has_engine(other, engine)
                && (other.run.is_none() && other.trip.is_none() && other.speed == 0.0)
                && other.segments().all(|segment| station.segments.contains(&segment))
        };
        let ways = self
            .trains()
            .values()
            .filter(is_waiting)
            .filter_map(|other| Some((other.id, self.way_round(other, &end, &self.blocked_for(other.id, &end))?)));
        ways.min_by(|(_, a), (_, b)| length_of(a).total_cmp(&length_of(b)))
    }

    /// Sends trains that wait aside, and locomotives that wait for trains, out of the way.
    pub(super) fn put_spare_away(&mut self) {
        let now = self.time().seconds();
        let is_waiting = |train: &Train| train.run.as_ref().is_none_or(|run| run.again_at > now + AGAIN);
        let is_idle = |train: &&Train| {
            train.is_spare && train.trip.is_none() && (now + i64::from(train.id)) % AGAIN == 0 && is_waiting(train)
        };
        let idle: Vec<i32> = self.trains().values().filter(is_idle).map(Train::id).collect();
        idle.into_iter().for_each(|id| self.put_away(id));
        let is_stuck = |train: &&Train| {
            let waits = train.trip.as_ref().is_some_and(|trip| trip.problem.is_some() && !trip.is_cancelled);
            train.is_spare && waits && train.speed == 0.0 && (now + i64::from(train.id)) % PATIENCE == 0
        };
        let stuck: Vec<i32> = self.trains().values().filter(is_stuck).map(Train::id).collect();
        stuck.into_iter().for_each(|id| self.look_for_another_way(id));
    }

    /// Lets a train that waits while it shunts take another way, as things are now. If there is none, it gives up the track that is
    /// kept for it, and is as one that waits aside.
    fn look_for_another_way(&mut self, id: i32) {
        let train = self.train(id);
        let Some(trip) = &train.trip else { return };
        let to = train.orders.last().map_or(&trip.destination, |order| &order.destination).clone();
        match self.way_round(train, &to, &self.blocked_for(id, &to)) {
            Some(plans) if plans[0].path.last() == trip.path.last() => {}
            Some(plans) => self.shunt(id, plans),
            None => {
                self.train_mut(id).orders.clear();
                self.end(id, None);
            }
        }
    }

    /// Sends a train to the nearest free track without a platform, unless it stands on one.
    fn put_away(&mut self, id: i32) {
        if let Some(plans) = self.way_aside(self.train(id)) {
            self.shunt(id, plans);
        }
    }

    /// The way of a train to the nearest free track of its station without a platform, from where it gets back if it has a
    /// timetable. None if there is none, or it stands on one.
    pub(super) fn way_aside(&self, train: &Train) -> Option<Vec<TripPlan>> {
        let is_within = |station: &&StationLayout| train.segments().all(|segment| station.segments.contains(&segment));
        let station = self.control().stations().iter().find(is_within)?;
        let mut tracks: Vec<_> = station.tracks.iter().filter(|track| track.platforms.is_empty()).collect();
        if tracks.iter().any(|track| train.segments().all(|segment| track.segments.contains(&segment))) {
            return None;
        }
        let busy = self.busy_track(station);
        let (blocked, reserved) = (self.blocked_for(train.id, &Destination::default()), self.reserved(train));
        tracks.retain(|track| {
            let is_used = |segment: &i32| {
                busy.contains(segment)
                    || blocked.under.contains(segment)
                    || reserved.contains(segment)
                    || self.control().is_taken(*segment)
            };
            track.length >= train.length() + SPARE_TRACK && !track.segments.iter().any(is_used)
        });
        tracks.sort_by(|a, b| a.place.distance(train.nose).total_cmp(&b.place.distance(train.nose)));
        let begins = self.places_to_begin(train);
        let gets_back = |plans: &Vec<TripPlan>| {
            let there =
                plans.iter().fold(train.clone(), |t, plan| self.after(&t, &plan.path, plan.stop, plan.reverses));
            begins.iter().any(|place| self.way_round(&there, place, &Blocked::default()).is_some())
        };
        let places = tracks.iter().take(MOST_TRACKS).filter_map(|track| self.ends_of_track(&track.segments));
        let mut ways = places.filter_map(|place| self.way_round(train, &place, &blocked));
        ways.find(|plans| train.run.is_none() || gets_back(plans))
    }

    /// Sends a locomotive along one or two ways, one after the other.
    pub(super) fn shunt(&mut self, id: i32, plans: Vec<TripPlan>) {
        let mut plans = plans.into_iter();
        let Some(first) = plans.next() else { return };
        self.set_out(id, &first);
        self.train_mut(id).orders =
            plans.map(|plan| Order { destination: plan.destination, kind: TripKind::Shunting }).collect();
    }

    /// The ways a locomotive takes to a place: straight there, or by turning round once or twice past a switch. None if there
    /// are none that keep clear of this track.
    pub(super) fn way_round(&self, train: &Train, to: &Destination, blocked: &Blocked) -> Option<Vec<TripPlan>> {
        let own: HashSet<i32> = train.segments().collect();
        let is_shut = |travel: &TrackTravel| {
            (blocked.has(travel) && !own.contains(&travel.segment_id)) || self.is_dark(train, *travel)
        };
        let ends = self.ends_at(to).into_iter().filter(|travel| self.is_goal(*travel, to));
        let mut leading = vec![self.leading_there(ends.collect(), is_shut)];
        for _ in 1..MOST_TURNS {
            let turns = leading[leading.len() - 1].iter().map(|travel| travel.reversed());
            leading.push(self.leading_there(turns.filter(|travel| !is_shut(travel)).collect(), is_shut));
        }
        (0..=MOST_TURNS).find_map(|turns| self.way_with_turns(train, to, blocked, &own, &leading[..turns]))
    }

    /// The same with as many turns as there are sets of track here: that from which the place is reached without a turn, that
    /// with one, and so on.
    fn way_with_turns(
        &self,
        train: &Train,
        to: &Destination,
        blocked: &Blocked,
        used: &HashSet<i32>,
        leading: &[HashSet<TrackTravel>],
    ) -> Option<Vec<TripPlan>> {
        let own: HashSet<i32> = train.segments().collect();
        let is_shut = |travel: &TrackTravel| blocked.has(travel) && !own.contains(&travel.segment_id);
        // Vehicles may stand on the same piece of track, on one side of it or the other.
        let is_way_open = |plan: &TripPlan| {
            let (travel, from) = if plan.reverses {
                let rear = train.rear().reversed();
                (rear, self.length_of(rear) - self.tail_of(train))
            } else {
                (train.head(), train.front)
            };
            let next = self.find_train_on(travel, from, train.id);
            next.is_none_or(|(other, _)| other.trip.is_some() || to.couple_to == Some(other.id))
        };
        let is_free = |plan: &TripPlan| {
            // The train to couple to stands on the last segment.
            let is_end = |travel: &TrackTravel| to.couple_to.is_some() && plan.path.last() == Some(travel);
            let mut taken = plan.path.iter().filter(|travel| is_shut(travel));
            plan.is_valid() && taken.all(is_end) && is_way_open(plan)
        };
        let Some((there, onward)) = leading.split_last() else {
            let direct = self.plan_from(train, used, to, Some(TripKind::Shunting));
            return (is_free(&direct) && self.gets_to_end(train, &direct)).then(|| vec![direct]);
        };
        let is_no_way = |travel: &TrackTravel| is_shut(travel) || self.is_dark(train, *travel);
        self.places_to_turn(train, there, is_no_way).into_iter().find_map(|place| {
            let there = Destination { stops: vec![place], ..Destination::default() };
            let first = self.plan_from(train, used, &there, Some(TripKind::Shunting));
            if !is_free(&first) || first.path.last() != Some(&place.travel) {
                return None;
            }
            let turned = self.after(train, &first.path, first.stop, first.reverses);
            let used = used.iter().copied().chain(first.path.iter().map(|travel| travel.segment_id)).collect();
            let mut plans = self.way_with_turns(&turned, to, blocked, &used, onward)?;
            plans.insert(0, first);
            Some(plans)
        })
    }

    /// Whether a way to the end of a train does not lead through that train from its other end.
    fn gets_to_end(&self, train: &Train, plan: &TripPlan) -> bool {
        let Some(other) = plan.destination.couple_to.and_then(|id| self.trains().get(&id)) else { return true };
        let Some((last, before)) = plan.path.split_last() else { return false };
        // The locomotive that has come with the train may still stand before it.
        let from = if before.is_empty() && !plan.reverses { train.front } else { 0.0 };
        !before.iter().skip(1).any(|travel| other.is_on(travel.segment_id))
            && self.find_train_on(*last, from, train.id).is_some_and(|(first, _)| first.id == other.id)
    }

    /// All track, with directions, from which one of these is reached without turning round and without shut track.
    fn leading_there(
        &self,
        mut open: Vec<TrackTravel>,
        is_shut: impl Fn(&TrackTravel) -> bool,
    ) -> HashSet<TrackTravel> {
        let mut leading: HashSet<TrackTravel> = open.iter().copied().collect();
        while let Some(travel) = open.pop() {
            let before = self.network().continuations(travel.reversed()).into_iter().map(TrackTravel::reversed);
            open.extend(before.filter(|t| !is_shut(t) && leading.insert(*t)));
        }
        leading
    }

    /// The segments of a station on the shortest ways from the lines to its platforms and to the other lines. Nothing should
    /// wait there for long.
    pub(super) fn busy_track(&self, station: &StationLayout) -> HashSet<i32> {
        let network = self.network();
        let travels = station.segments.iter().flat_map(|id| [true, false].map(|on| TrackTravel::new(*id, on)));
        let is_entry = |travel: &TrackTravel| {
            let before = network.continuations(travel.reversed());
            before.iter().any(|before| !station.segments.contains(&before.segment_id))
        };
        let entries: Vec<TrackTravel> = travels.filter(is_entry).collect();
        let exits = entries.iter().map(|entry| {
            let point = network.curve(entry.segment_id).point_at(self.length_of(*entry) / 2.0);
            Destination { stops: vec![StopPoint { travel: entry.reversed(), point }], ..Destination::default() }
        });
        let platforms = station.platforms.iter().map(|id| &network.platforms()[id]);
        let places = platforms.flat_map(|platform| Destination::along(network, platform, 0.0));
        let goals: Vec<Destination> = exits.chain(places).collect();
        let ways = entries.iter().flat_map(|entry| {
            goals.iter().filter_map(|goal| self.search_goal([*entry], slice::from_ref(goal), |_| false, f32::INFINITY))
        });
        ways.flat_map(|way| way.travels).map(|travel| travel.segment_id).collect()
    }

    /// Where a train could stop, the nearest ones first, so that it gets onto this track from there by turning round.
    fn places_to_turn(
        &self,
        train: &Train,
        leading: &HashSet<TrackTravel>,
        is_shut: impl Fn(&TrackTravel) -> bool,
    ) -> Vec<StopPoint> {
        let network = self.network();
        let mut places = Vec::new();
        // How far a train has gone where a segment begins, and how far from where it has met the way back.
        let mut found: Vec<(TrackTravel, Option<f32>)> = Vec::new();
        let mut next: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
        let mut seen: HashSet<TrackTravel> = HashSet::new();
        for (travel, left) in
            [(train.head(), self.length_of(train.head()) - train.front), (train.rear().reversed(), self.tail_of(train))]
        {
            seen.insert(travel);
            for onward in network.continuations(travel).into_iter().filter(|t| !is_shut(t)) {
                next.push(Reverse((left.max(0.0).to_bits(), found.len())));
                found.push((onward, None));
            }
        }
        while let Some(Reverse((gone, index))) = next.pop() {
            let (travel, met) = found[index];
            if !seen.insert(travel) {
                continue;
            }
            let length = self.length_of(travel);
            let met = met.or_else(|| leading.contains(&travel.reversed()).then_some(0.0));
            if let Some(met) = met {
                let along = (train.length() + PAST - met).max(PAST);
                let is_end = network.continuations(travel).is_empty()
                    || network.signal_at_end(travel).is_some_and(TrackSignal::is_main);
                let room = length - if is_end { self.stop_before(travel, train.length()) } else { 0.0 };
                if along <= room && !self.is_fouling(travel, along) {
                    let point = network.curve(travel.segment_id).point_at(travel.along(length, along));
                    places.push(StopPoint { travel, point });
                    if places.len() == MOST_PLACES {
                        break;
                    }
                }
            }
            for onward in network.continuations(travel).into_iter().filter(|t| !is_shut(t)) {
                next.push(Reverse(((f32::from_bits(gone) + length).to_bits(), found.len())));
                found.push((onward, met.map(|met| met + length)));
            }
        }
        places
    }

    /// What the others leave no room on for a train on its way to a place.
    pub(super) fn blocked_for(&self, id: i32, to: &Destination) -> Blocked {
        let now = self.time().seconds();
        let mut blocked = Blocked::default();
        for other in self.trains().values().filter(|other| other.id != id) {
            let trip = other.trip.as_ref().filter(|trip| !trip.is_cancelled);
            match trip {
                Some(trip) => blocked.under.extend(self.under(other, &trip.path, &HashSet::new())),
                None => blocked.under.extend(other.segments()),
            }
            // Coaches wait for their locomotive.
            if to.couple_to == Some(other.id) {
                continue;
            }
            let leaves = self.next_departure(other).filter(|leaves| *leaves <= now + CLEAR_FOR);
            let later = leaves.and_then(|_| other.run.as_ref()?.ahead.first()).map(|leg| &leg.trip);
            let paths = trip.into_iter().chain(later).flat_map(|trip| &trip.path);
            blocked.oncoming.extend(paths.map(|travel| travel.reversed()));
        }
        blocked
    }

    /// Lets a locomotive that has turned round go on, if there is a way now. Otherwise it is as one that waits.
    pub(super) fn shunt_on(&mut self, id: i32, to: &Destination) {
        let train = self.train(id);
        if to.couple_to.is_some_and(|other| !self.trains().contains_key(&other)) {
            return;
        }
        if let Some(plans) = self.way_round(train, to, &self.blocked_for(id, to)) {
            self.shunt(id, plans);
        }
    }
}

fn length_of(plans: &[TripPlan]) -> f32 {
    plans.iter().map(|plan| plan.length).sum()
}
