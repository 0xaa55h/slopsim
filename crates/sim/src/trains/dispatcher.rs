//! Finds ways for trains and sets routes ahead of them.

use super::meeting::{DETOUR_FACTOR, DETOUR_METRES};
use super::power_supply::Supply;
use super::{Destination, Fleet, Train, Trip, TripKind, TripPlan};
use crate::math::sum;
use crate::signals::limit_signs::{borders, is_on_line};
use crate::signals::{Interlocking, Route, RouteId, RouteUse, SignalType, TrackSignal};
use crate::tracks::path_finder::{self, Question, TrackPath};
use crate::tracks::{TrackNetwork, TrackTravel};
use std::collections::HashSet;
use std::slice;

/// Routes are set this many metres before the train would have to brake for the signal.
const FORESIGHT: f32 = 500.0;
const SECONDS_BETWEEN: f32 = 0.5;
const SECONDS_WAITING: f32 = 3.0;
const MOST_DETOURS: usize = 8;
// Trains on two tracks that meet pass each other if the tracks are this far apart.
const CLEARANCE: f32 = 3.5;

/// A train that would leave from here: with its leading end this many metres along the first segment.
#[derive(Clone, Copy)]
struct Departure {
    reverses: bool,
    from: TrackTravel,
    passed: f32,
}

impl Fleet {
    /// Without a kind it is the usual one for the destination.
    pub(super) fn plan_for(&self, train: &Train, destination: &Destination, kind: Option<TripKind>) -> TripPlan {
        self.plan_from(train, &HashSet::new(), destination, kind)
    }

    /// The same for a train that will have left some track by then.
    pub(super) fn plan_from(
        &self,
        train: &Train,
        used: &HashSet<i32>,
        destination: &Destination,
        kind: Option<TripKind>,
    ) -> TripPlan {
        let refuse = |problem: String| TripPlan::refused(destination.clone(), problem);
        if !train.is_powered() {
            return refuse("Vlak nemá lokomotivu".into());
        }

        let mut own: HashSet<i32> = train.segments().chain(used.iter().copied()).collect();
        if let Some(target) = destination.couple_to {
            own.extend(self.trains()[&target].segments());
        }
        let is_shut_in = |path: &[TrackTravel], at: Departure| self.is_shut_in(train, path, at.passed, destination);
        let length_of = |path: &[TrackTravel], at: Departure| self.length_to(train, path, at.passed, destination);

        let ahead = self.departure(train, false);
        let mut chosen = self.find_way(train, ahead, destination, &own).map(|path| (ahead, path));
        let is_poor =
            chosen.as_ref().is_none_or(|(_, path)| destination.couple_to.is_some() || is_shut_in(path, ahead));
        if train.speed == 0.0 && is_poor {
            let back = self.departure(train, true);
            let is_better = |way: &Vec<TrackTravel>| {
                chosen.as_ref().is_none_or(|(_, path)| {
                    !is_shut_in(way, back)
                        && (destination.couple_to.is_none()
                            || length_of(way, back) < length_of(path, ahead)
                            || is_shut_in(path, ahead))
                })
            };
            if let Some(way) = self.find_way(train, back, destination, &own).filter(is_better) {
                chosen = Some((back, way));
            }
        }
        let Some((departure, path)) = chosen else {
            return self.explain(train, destination);
        };

        let last = path[path.len() - 1];
        let stop = self.goal(train, last, destination);
        let length = length_of(&path, departure);
        let border = self.find_border_problem(&path, stop);
        let kind = if destination.couple_to.is_some() {
            TripKind::Shunting
        } else {
            let is_to_shunt = destination.node_id.is_some()
                && self.network().signal_at_end(last).is_some_and(|s| s.kind == SignalType::Shunting);
            kind.unwrap_or(if is_to_shunt && border.is_none() { TripKind::Shunting } else { TripKind::Train })
        };
        let problem = if destination.couple_to.is_some() {
            None
        } else if train.speed == 0.0 && path.len() == 1 && length < 0.5 {
            Some("Vlak už tam stojí")
        } else if length < train.braking_distance() {
            Some("Tam už vlak nestihne zabrzdit")
        } else if destination.node_id.is_none() && self.is_fouling(last, stop) {
            Some("Moc blízko výhybky, překážel by")
        } else if kind == TripKind::Shunting {
            border
        } else {
            None
        };
        TripPlan {
            destination: destination.clone(),
            kind,
            stop,
            reverses: departure.reverses,
            length: if destination.couple_to.is_some() { length.max(0.0) } else { length },
            problem: problem.map(str::to_owned),
            lacks_power: false,
            path,
        }
    }

    /// Why shunting must not go all along a way.
    fn find_border_problem(&self, path: &[TrackTravel], stop: f32) -> Option<&'static str> {
        let network = self.network();
        let last = path.len() - 1;
        if is_on_line(network, path[last]) {
            return Some("Na trať se neposunuje");
        }
        // Before that it may leave a station, as a train.
        let from = self.shunting_from(TripKind::Shunting, true, false, path).unwrap_or(path.len());
        let is_passed = borders(network).any(|border| {
            let at = path.iter().skip(from).position(|t| *t == border.travel).map(|i| from + i);
            at.is_some_and(|at| at < last || stop > border.along)
        });
        is_passed.then_some("Posun smí jen k označníku")
    }

    /// The index in a way of the first segment on which a trip is shunting, or none if it is not up to
    /// the end. `is_shunting` tells whether it is already, `is_outside` whether it has left the station.
    fn shunting_from(
        &self,
        kind: TripKind,
        is_shunting: bool,
        mut is_outside: bool,
        path: &[TrackTravel],
    ) -> Option<usize> {
        if kind == TripKind::Train {
            return None;
        }
        let mut from = is_shunting.then_some(0);
        for (i, pair) in path.windows(2).enumerate() {
            if let Some(leaves) = self.leaves(pair[0], pair[1]) {
                (from, is_outside) = (None, leaves);
            } else if !is_outside && self.network().signal_at_end(pair[0]).is_some_and(TrackSignal::is_main) {
                from = from.or(Some(i + 1));
            }
        }
        from
    }

    /// Whether going on from one segment to the next leads out of a station, or into one. None if it does neither.
    pub(super) fn leaves(&self, from: TrackTravel, to: TrackTravel) -> Option<bool> {
        let facing = self.network().signal_at_end(from);
        let passed = self.network().signal_at_end(to.reversed());
        let is_line = |s: &TrackSignal| s.is_automatic();
        if passed.is_some_and(|s| s.kind == SignalType::Entry || is_line(s)) || facing.is_some_and(is_line) {
            Some(true)
        } else {
            facing.is_some_and(|s| s.kind == SignalType::Entry).then_some(false)
        }
    }

    /// The same for what is left of a trip.
    pub(super) fn shunting_part(&self, trip: &Trip) -> Option<usize> {
        self.shunting_from(trip.kind, trip.is_shunting, trip.is_outside, &trip.path)
    }

    /// Why there is no way to a destination.
    fn explain(&self, train: &Train, destination: &Destination) -> TripPlan {
        let ahead = self.departure(train, false);
        let backs = train.speed == 0.0 && self.find_shortest(train, ahead, destination, false).is_none();
        let departure = if backs { self.departure(train, true) } else { ahead };
        let lit = || self.find_shortest(train, departure, destination, true);
        let way = (!self.is_dark(train, departure.from))
            .then(lit)
            .flatten()
            .or_else(|| self.find_shortest(train, departure, destination, false));
        let Some(way) = way else {
            return TripPlan::refused(destination.clone(), "Tam se vlak odsud nedostane".into());
        };
        let needed = train.needed_supply().unwrap_or_default();
        let problem = if self.judge_way(train, &way.travels, departure, destination) == Supply::StopsInNeutral {
            "Vlak by zastavil v neutrálním úseku bez proudu".into()
        } else if self.has_power(train) {
            format!("Cesta tam není celá pod trolejí {needed}")
        } else {
            format!("Vlak tu nemá proud, potřebuje trolej {needed}")
        };
        TripPlan { lacks_power: true, ..TripPlan::refused(destination.clone(), problem) }
    }

    fn departure(&self, train: &Train, reverses: bool) -> Departure {
        if reverses {
            let rear = train.rear();
            Departure { reverses, from: rear.reversed(), passed: self.length_of(rear) - self.tail_of(train) }
        } else {
            Departure { reverses, from: train.head(), passed: train.front }
        }
    }

    fn length_to(&self, train: &Train, path: &[TrackTravel], passed: f32, destination: &Destination) -> f32 {
        let (last, before) = path.split_last().expect("a way has segments");
        sum(before.iter().map(|t| self.length_of(*t))) + self.goal(train, *last, destination) - passed
    }

    /// Whether another train stands in the way on the very track the train is on.
    fn is_shut_in(&self, train: &Train, path: &[TrackTravel], passed: f32, destination: &Destination) -> bool {
        self.find_train_on(path[0], passed, train.id).is_some_and(|(other, at)| {
            other.trip.is_none()
                && destination.couple_to != Some(other.id)
                && (path.len() > 1 || self.stop_on(path[0], destination, train.length()).is_some_and(|stop| at < stop))
        })
    }

    /// Sets the routes a train needs soon.
    pub(super) fn dispatch(&mut self, train: &Train, trip: &mut Trip, seconds: f32) {
        trip.until_dispatch -= seconds;
        if trip.is_cancelled || trip.until_dispatch > 0.0 {
            return;
        }
        // With timetables there is more to look at, and no hurry for one that waits anyway.
        let is_waiting = train.speed == 0.0 && trip.problem.is_some() && !self.timetables.is_empty();
        trip.until_dispatch = if is_waiting { SECONDS_WAITING } else { SECONDS_BETWEEN };
        (trip.problem, trip.gives_way) = (None, false);
        trip.may_call_on_at = None;
        if !trip.is_started && !self.set_off(train, trip) {
            return;
        }

        let mut reach = train.braking_distance() + FORESIGHT;
        // It will only enter a neutral section when it can get out of it.
        for gap in self.neutral_ahead(train, &trip.path) {
            if gap.from < reach {
                reach = reach.max(gap.to + FORESIGHT);
            }
        }
        let mut distance = self.length_of(trip.path[0]) - train.front;
        let mut i = 0;
        while i + 1 < trip.path.len() && distance <= reach {
            // It changes with the path.
            let shunting = self.shunting_part(trip);
            let signal = self.network().signal_at_end(trip.path[i]).copied();
            if let Some(signal) = signal.filter(|s| stops(s, i + 1, shunting))
                && !self.clear_signal(train, trip, &signal, i)
            {
                return;
            }
            distance += self.length_of(trip.path[i + 1]);
            i += 1;
        }
    }

    /// Whether a signal lets a train go on along its path, from this index on.
    pub(super) fn is_clear(&self, trip: &Trip, signal: &TrackSignal, next: usize) -> bool {
        let control = self.control();
        let shunting = self.shunting_part(trip);
        let leg = leg_from(self.network(), &trip.path, next, shunting);
        if signal.is_automatic() {
            return control.may_pass(signal) || self.may_draw_up(trip, leg);
        }
        (control.may_pass(signal) || control.is_calling_on(signal))
            && control
                .route_from(signal.id)
                .is_some_and(|route| leads(route, leg, may_shunt(trip, leg, next, shunting)))
    }

    /// Whether a train may pass an automatic signal at stop because only the train to couple to is beyond it.
    fn may_draw_up(&self, trip: &Trip, leg: &[TrackTravel]) -> bool {
        is_to_couple(trip, leg)
            && !leg[..leg.len() - 1].iter().any(|t| self.control().is_occupied(t.segment_id))
            && self.control().is_way_laid(leg)
    }

    /// Adapts a trip to changed track.
    pub(super) fn repair(&mut self, train: &Train, trip: &mut Trip) {
        let mut path: Vec<TrackTravel> = Vec::new();
        let mut is_whole = true;
        for travel in &trip.path {
            let parts = self.control().current(*travel);
            is_whole = !parts.is_empty();
            if !is_whole {
                break;
            }
            for part in parts {
                if !path.contains(&part) {
                    path.push(part);
                }
            }
        }
        // A divided last segment may leave a part beyond the destination.
        if let Some(goal) = path.iter().position(|t| self.is_goal(*t, &trip.destination)) {
            path.truncate(goal + 1);
        }
        let at = train.head();
        if let Some(passed) = path.iter().position(|t| *t == at) {
            path.drain(..passed);
        }
        if path.first() != Some(&at) {
            (path, is_whole) = (vec![at], false);
        }
        self.set_path(train, trip, path);
        // The wire may have been changed along the way.
        let leads = is_whole && self.is_goal(trip.path[trip.path.len() - 1], &trip.destination);
        if trip.is_cancelled || (leads && self.has_power_along(train, &trip.path, trip.stop)) {
            return;
        }

        cancel_routes(self.control_mut(), trip);
        trip.is_started = false;
        trip.until_dispatch = 0.0;
        let own = train.segments().collect();
        if let Some(other) = self.find_way(train, self.departure(train, false), &trip.destination, &own) {
            self.set_path(train, trip, other);
            return;
        }
        trip.is_cancelled = true;
        trip.problem = Some(if leads {
            format!("Cesta dál není pod trolejí {}", train.needed_supply().unwrap_or_default())
        } else {
            "Cesta k cíli už nevede".into()
        });
    }

    /// Locks the way from where the train stands to the first main signal.
    fn set_off(&mut self, train: &Train, trip: &mut Trip) -> bool {
        let own: HashSet<i32> = train.segments().collect();
        trip.is_shunting = self.shunting_from(trip.kind, true, trip.is_outside, &trip.path) == Some(0)
            && !is_on_line(self.network(), trip.path[0]);
        let leg = self.leg_from(trip, 0);
        let needs_direction =
            trip.path.len() > 1 && self.network().signal_at_end(leg[0]).is_some_and(TrackSignal::is_automatic);
        // On its own piece of track there is nothing to lock, unless it needs the direction of a line.
        if leg.len() > 1 || needs_direction {
            let usage = self.use_of(trip, &trip.path, 0, false);
            if !self.may_meet(train, trip, 0, None, &own) || !self.may_go_first(train, trip, 0, None) {
                return false;
            }
            let leg = self.leg_from(trip, 0);
            let replaced = self.shunting_routes_along(&leg);
            let mut plan = self.control_mut().replace_with_train_route(&replaced, &leg, &own, usage);
            if !plan.is_valid() && leg.len() > 1 && self.detour(train, trip, 0, None, &own) {
                if !self.may_meet(train, trip, 0, None, &own) || !self.may_go_first(train, trip, 0, None) {
                    return false;
                }
                let leg = self.leg_from(trip, 0);
                let usage = self.use_of(trip, &trip.path, 0, false);
                plan = self.control_mut().set_train_route(None, &leg, &own, usage);
            }
            if !plan.is_valid() {
                trip.problem = plan.problem;
                return false;
            }
            trip.routes.extend(plan.routes.iter().map(|r| r.id));
        }
        trip.is_started = true;
        true
    }

    /// Routes the player has set from shunting signals on this leg, the way the train is to go. No
    /// other train can use them, as trips do not begin at shunting signals.
    fn shunting_routes_along(&self, leg: &[TrackTravel]) -> Vec<RouteId> {
        let mut routes = Vec::new();
        for (i, travel) in leg[..leg.len() - 1].iter().enumerate() {
            let signal = self.network().signal_at_end(*travel).filter(|s| s.kind == SignalType::Shunting);
            if let Some(route) = signal.and_then(|s| self.control().route_from(s.id))
                && route.path.iter().zip(&leg[i + 1..]).all(|(own, wanted)| own == wanted)
            {
                routes.push(route.id);
            }
        }
        routes
    }

    /// Gets a signal at the end of a path's segment to clear, if possible.
    fn clear_signal(&mut self, train: &Train, trip: &mut Trip, signal: &TrackSignal, at: usize) -> bool {
        let leg = self.leg_from(trip, at + 1);
        if signal.is_automatic() {
            let is_open = self.control_mut().lay_switches(&leg) && self.control().may_pass(signal);
            if is_open || self.may_draw_up(trip, &leg) {
                return true;
            }
            trip.problem = Some("Oddíl není volný".into());
            return false;
        }

        let shunting = self.shunting_part(trip);
        let mut route = self.control().route_from(signal.id).cloned();
        if let Some(other) = route.take_if(|r| !leads(r, &leg, may_shunt(trip, &leg, at + 1, shunting))) {
            if let Some(own) = trip.routes.iter().position(|id| *id == other.id) {
                trip.routes.remove(own);
                self.control_mut().cancel(other.id);
            } else if self.adopt(train, trip, &other, at) {
                // The player has set it, so it takes precedence.
                route = Some(other);
            } else {
                trip.problem = Some("Z návěstidla je postavená jiná cesta".into());
                return false;
            }
        }
        if let Some(route) = route {
            if !trip.routes.contains(&route.id) {
                trip.routes.push(route.id);
            }
            return true;
        }

        let own = train.segments().collect();
        if !self.may_meet(train, trip, at, Some(signal), &own) || !self.may_go_first(train, trip, at, Some(signal)) {
            return false;
        }
        let leg = self.leg_from(trip, at + 1);
        let none = HashSet::new();
        let usage = self.use_of(trip, &trip.path, at + 1, true);
        let mut plan = self.control_mut().set_train_route(Some(signal), &leg, &none, usage);
        if !plan.is_valid() && self.detour(train, trip, at, Some(signal), &own) {
            if !self.may_meet(train, trip, at, Some(signal), &own) || !self.may_go_first(train, trip, at, Some(signal))
            {
                return false;
            }
            let leg = self.leg_from(trip, at + 1);
            let usage = self.use_of(trip, &trip.path, at + 1, true);
            plan = self.control_mut().set_train_route(Some(signal), &leg, &none, usage);
        }
        if !plan.is_valid() && usage == RouteUse::Train && trip.destination.couple_to.is_none() {
            // Never on its own: that is for the player to allow.
            let leg = self.leg_from(trip, at + 1);
            if trip.called_on_at == Some(signal.id) {
                plan = self.control_mut().set_train_route(Some(signal), &leg, &none, RouteUse::CallOn);
            } else if self.control().plan_train_route(Some(signal), &leg, &none, RouteUse::CallOn).is_valid() {
                trip.may_call_on_at = Some(signal.id);
            }
        }
        let is_set = plan.is_valid();
        trip.routes.extend(plan.routes.iter().map(|r| r.id));
        trip.problem = plan.problem;
        is_set
    }

    /// Whether a train may go on along its next leg without blocking the way of others that come towards it. If it may
    /// only on another track, its path is changed. Shunting and what the player has allowed are not looked at.
    fn may_meet(
        &self,
        train: &Train,
        trip: &mut Trip,
        at: usize,
        signal: Option<&TrackSignal>,
        own: &HashSet<i32>,
    ) -> bool {
        let start = if signal.is_some() { at + 1 } else { 0 };
        let oncoming = |trip: &Trip| {
            if self.use_of(trip, &trip.path, start, signal.is_some()) != RouteUse::Train
                || signal.is_some_and(|signal| trip.called_on_at == Some(signal.id))
            {
                return None;
            }
            self.find_oncoming(train, trip, at, start + self.leg_from(trip, start).len() - 1)
        };
        let Some(other) = oncoming(trip) else {
            return true;
        };
        let mut around = trip.clone();
        if self.detour(train, &mut around, at, signal, own) && oncoming(&around).is_none() {
            *trip = around;
            return true;
        }
        trip.problem = Some(format!("Naproti jede {}", self.name_of(self.train(other))));
        false
    }

    /// Whether a train may go on along its next leg before all more important ones. What the player has allowed is not
    /// looked at, nor is a leg that is taken anyway, so that it can look for another way.
    fn may_go_first(&self, train: &Train, trip: &mut Trip, at: usize, signal: Option<&TrackSignal>) -> bool {
        if signal.is_some_and(|signal| trip.called_on_at == Some(signal.id)) {
            return true;
        }
        let start = if signal.is_some() { at + 1 } else { 0 };
        let usage = self.use_of(trip, &trip.path, start, signal.is_some());
        let is_shunting = matches!(usage, RouteUse::Shunting | RouteUse::ShuntingThrough);
        let end = start + self.leg_from(trip, start).len() - 1;
        let Some(other) = self.find_preferred(train, trip, (start, end), is_shunting) else {
            return true;
        };
        let leg = self.leg_from(trip, start);
        let own = if signal.is_some() { HashSet::new() } else { train.segments().collect() };
        if !self.control().plan_train_route(signal, &leg, &own, usage).is_valid() {
            return true;
        }
        trip.problem = Some(format!("Přednost má {}", self.name_of(self.train(other))));
        trip.gives_way = true;
        false
    }

    /// Goes along with another route, if the destination can be reached from its end.
    fn adopt(&self, train: &Train, trip: &mut Trip, route: &Route, at: usize) -> bool {
        if route.is_shunting {
            return false;
        }
        let mut path = trip.path[..=at].to_vec();
        if let Some(goal) = route.path.iter().position(|t| self.is_goal(*t, &trip.destination)) {
            path.extend(&route.path[..=goal]);
        } else {
            let end = route.path[route.path.len() - 1];
            let onward = self.search_goal(
                self.network().continuations(end),
                slice::from_ref(&trip.destination),
                |t| self.is_dark(train, t),
                f32::INFINITY,
            );
            let Some(onward) = onward else {
                return false;
            };
            path.extend(&route.path);
            path.extend(onward.travels);
        }
        let stop = self.goal(train, path[path.len() - 1], &trip.destination);
        if !self.has_power_along(train, &path, stop) {
            return false;
        }
        self.set_path(train, trip, path);
        true
    }

    /// Changes the rest of a path so that its next leg avoids taken track. False if there is no reasonable way.
    fn detour(
        &self,
        train: &Train,
        trip: &mut Trip,
        at: usize,
        signal: Option<&TrackSignal>,
        own: &HashSet<i32>,
    ) -> bool {
        let (kept, rest) = trip.path.split_at(at + 1);
        let longest = sum(rest.iter().map(|t| self.length_of(*t))) * DETOUR_FACTOR + DETOUR_METRES;
        // A train to couple to is reached at one of its ends, not through it.
        let target = trip.destination.couple_to.and_then(|id| self.trains().get(&id));
        let is_through = |t: TrackTravel| {
            target.is_some_and(|other| other.is_on(t.segment_id)) && !self.is_goal(t, &trip.destination)
        };
        let mut avoided: HashSet<i32> = HashSet::new();
        let mut leg = self.leg_from(trip, at + 1);
        for _ in 0..MOST_DETOURS {
            let before = avoided.len();
            avoided.extend(leg.iter().map(|t| t.segment_id).filter(|id| self.is_taken(*id, own)));
            if avoided.len() == before {
                avoided.extend(leg.last().map(|t| t.segment_id));
            }
            let found = self.search_goal(
                self.network().continuations(kept[at]),
                slice::from_ref(&trip.destination),
                |t| avoided.contains(&t.segment_id) || is_through(t) || self.is_dark(train, t),
                longest,
            );
            let Some(found) = found else {
                return false;
            };
            let path = [kept, &found.travels].concat();
            let shunting = self.shunting_from(trip.kind, trip.is_shunting, trip.is_outside, &path);
            leg = leg_from(self.network(), &path, at + 1, shunting).to_vec();
            let usage = self.use_of(trip, &path, if signal.is_some() { at + 1 } else { 0 }, signal.is_some());
            let plan = match signal {
                Some(_) => self.control().plan_train_route(signal, &leg, &HashSet::new(), usage),
                None => self.control().plan_train_route(None, &path[..=at + leg.len()], own, usage),
            };
            let stop = self.goal(train, path[path.len() - 1], &trip.destination);
            if plan.is_valid() && self.has_power_along(train, &path, stop) {
                self.set_path(train, trip, path);
                return true;
            }
        }
        false
    }

    /// The shortest way on which the train has power, or a free one if it is not much longer.
    fn find_way(
        &self,
        train: &Train,
        departure: Departure,
        destination: &Destination,
        own: &HashSet<i32>,
    ) -> Option<Vec<TrackTravel>> {
        let works = |way: &TrackPath| self.judge_way(train, &way.travels, departure, destination) == Supply::Works;
        // The leading end itself may be without a wire, if a locomotive pushes from behind.
        let is_avoided = |t: TrackTravel| t != departure.from && self.is_dark(train, t);
        let shortest = self
            .find_shortest(train, departure, destination, true)
            .filter(works)
            .or_else(|| self.find_shortest(train, departure, destination, false).filter(works))?;
        let taken = self.control().all_taken();
        let is_taken = |id: &i32| !own.contains(id) && taken.contains(id);
        // The shortest way is the best free one, too.
        if !shortest.travels.iter().any(|t| is_taken(&t.segment_id) || is_avoided(*t)) {
            return Some(shortest.travels);
        }
        let longest = shortest.length * DETOUR_FACTOR + DETOUR_METRES;
        let is_blocked = |t: TrackTravel| is_taken(&t.segment_id) || is_avoided(t);
        let goals = self.goals_from(train, departure, destination);
        let free = path_finder::search_within(self.network(), &[departure.from], &goals, is_blocked, longest);
        Some(free.filter(works).unwrap_or(shortest).travels)
    }

    /// The shortest way along the track, with power all the way but for where it begins, or with or without.
    fn find_shortest(
        &self,
        train: &Train,
        departure: Departure,
        destination: &Destination,
        needs_power: bool,
    ) -> Option<TrackPath> {
        let wires = needs_power.then(|| self.usable_wires(train));
        let goals = self.goals_from(train, departure, destination);
        self.network().shortest_way(Question { from: departure.from, goals, wires })
    }

    /// Every segment on which a way of a train to a destination may end.
    fn goals_from(&self, train: &Train, departure: Departure, destination: &Destination) -> Vec<TrackTravel> {
        debug_assert!(train.is_on(departure.from.segment_id));
        let mut goals = self.ends_at(destination);
        goals.retain(|t| {
            self.stop_on(*t, destination, train.length()).is_some_and(|stop| {
                // A train standing a little too far is there all the same.
                *t != departure.from || stop > departure.passed - self.stop_before(*t, train.length()) - 0.5
            })
        });
        goals
    }

    /// The shortest way to any of these destinations that is no longer than this.
    pub(super) fn search_goal(
        &self,
        first: impl IntoIterator<Item = TrackTravel>,
        destinations: &[Destination],
        is_blocked: impl Fn(TrackTravel) -> bool,
        longest: f32,
    ) -> Option<TrackPath> {
        let network = self.network();
        let mut goals: Vec<TrackTravel> =
            destinations.iter().flat_map(|destination| self.ends_at(destination)).collect();
        goals.retain(|t| destinations.iter().any(|destination| self.is_goal(*t, destination)));
        let first: Vec<TrackTravel> = first.into_iter().collect();
        path_finder::search_within(network, &first, &goals, is_blocked, longest)
    }

    /// Every segment that a way to a destination can end with. Not all of them have to do.
    pub(super) fn ends_at(&self, destination: &Destination) -> Vec<TrackTravel> {
        if let Some(node) = destination.node_id {
            let ways = self.network().segments_at(node).iter();
            return ways
                .flat_map(|segment| {
                    let ends = [true, false].into_iter().filter(|forward| segment.node_at(*forward) == node);
                    ends.map(|forward| TrackTravel::new(segment.id, forward))
                })
                .collect();
        }
        destination.stops.iter().flat_map(|stop| self.control().current(stop.travel)).collect()
    }

    /// Whether no locomotive of the train would work there, nor could it coast.
    pub(super) fn is_dark(&self, train: &Train, travel: TrackTravel) -> bool {
        !self.may_use(train, travel.segment_id)
    }

    fn has_power_along(&self, train: &Train, path: &[TrackTravel], stop: f32) -> bool {
        self.judge(train, path, train.front, stop, false) == Supply::Works
    }

    fn judge_way(&self, train: &Train, way: &[TrackTravel], departure: Departure, destination: &Destination) -> Supply {
        let stop = self.goal(train, way[way.len() - 1], destination);
        self.judge(train, way, departure.passed, stop, departure.reverses)
    }

    fn is_taken(&self, segment_id: i32, own: &HashSet<i32>) -> bool {
        !own.contains(&segment_id) && self.control().is_taken(segment_id)
    }

    pub(super) fn is_goal(&self, travel: TrackTravel, destination: &Destination) -> bool {
        self.stop_on(travel, destination, 0.0).is_some()
    }

    /// Metres along the last segment of a way that has been found to lead to the destination.
    fn goal(&self, train: &Train, travel: TrackTravel, destination: &Destination) -> f32 {
        self.stop_on(travel, destination, train.length()).expect("the way ends at the destination")
    }

    /// Metres along a segment to where a train of this length with this destination stops, or none if that is elsewhere.
    fn stop_on(&self, travel: TrackTravel, destination: &Destination, length: f32) -> Option<f32> {
        let (network, control) = (self.network(), self.control());
        let curve = network.curve(travel.segment_id);
        let last = || curve.length - self.stop_before(travel, length);
        if let Some(node) = destination.node_id {
            return (network.node_at_end(travel).id == node && control.is_route_end(travel)).then(last);
        }
        for stop in &destination.stops {
            if stop.travel.forward != travel.forward || !control.current(stop.travel).contains(&travel) {
                continue;
            }
            let at = curve.closest_distance(stop.point);
            if curve.point_at(at).distance(stop.point) > 0.1 {
                continue;
            }
            let along = travel.along(curve.length, at);
            if destination.couple_to.is_some() {
                return Some(along);
            }
            let is_end = network.signal_at_end(travel).is_some_and(TrackSignal::is_main)
                || network.continuations(travel).is_empty();
            return Some(if is_end { along.min(last()) } else { along });
        }
        None
    }

    fn set_path(&self, train: &Train, trip: &mut Trip, path: Vec<TrackTravel>) {
        let last = path[path.len() - 1];
        trip.stop = self
            .stop_on(last, &trip.destination, train.length())
            .unwrap_or_else(|| self.length_of(last) - self.stop_before(last, train.length()));
        trip.path = path;
        // It may lead out of the station now.
        trip.is_shunting = trip.is_shunting && self.shunting_part(trip) == Some(0);
    }

    /// Whether a train standing here would be in the way of trains on a track that joins this one ahead.
    pub(super) fn is_fouling(&self, travel: TrackTravel, stop: f32) -> bool {
        let network = self.network();
        let curve = network.curve(travel.segment_id);
        let point = curve.point_at(travel.along(curve.length, stop));
        network
            .continuations(travel)
            .into_iter()
            .flat_map(|next| network.continuations(next.reversed()))
            .filter(|other| other.segment_id != travel.segment_id)
            .any(|other| network.curve(other.segment_id).distance_to(point) < CLEARANCE)
    }

    fn leg_from(&self, trip: &Trip, start: usize) -> Vec<TrackTravel> {
        leg_from(self.network(), &trip.path, start, self.shunting_part(trip)).to_vec()
    }

    /// How the leg of a way that starts there is to be set, behind a signal or from under the train.
    fn use_of(&self, trip: &Trip, path: &[TrackTravel], start: usize, has_signal: bool) -> RouteUse {
        let shunting = self.shunting_from(trip.kind, trip.is_shunting, trip.is_outside, path);
        let is_last = start + leg_from(self.network(), path, start, shunting).len() == path.len();
        if shunting.is_some_and(|from| start >= from) {
            return if is_last { RouteUse::Shunting } else { RouteUse::ShuntingThrough };
        }
        match (is_last && trip.destination.couple_to.is_some(), has_signal) {
            // The player has asked for just that.
            (true, true) => RouteUse::CallOn,
            (true, false) => RouteUse::Shunting,
            (false, _) => RouteUse::Train,
        }
    }
}

/// Ends a train's trip, if it has one, and tells what became of it.
pub(super) fn end_trip(control: &mut Interlocking, train: &mut Train, notice: Option<String>) {
    train.notice = notice;
    if let Some(mut trip) = train.trip.take() {
        cancel_routes(control, &mut trip);
    }
}

fn cancel_routes(control: &mut Interlocking, trip: &mut Trip) {
    for route in trip.routes.drain(..) {
        control.cancel(route);
    }
}

fn is_to_couple(trip: &Trip, leg: &[TrackTravel]) -> bool {
    trip.destination.couple_to.is_some() && leg.last() == trip.path.last()
}

/// Whether a shunting route will do for the leg that starts at this index.
fn may_shunt(trip: &Trip, leg: &[TrackTravel], start: usize, shunting: Option<usize>) -> bool {
    shunting.is_some_and(|from| start >= from) || is_to_couple(trip, leg)
}

fn leads(route: &Route, leg: &[TrackTravel], may_shunt: bool) -> bool {
    (may_shunt || !route.is_shunting) && route.path.starts_with(leg)
}

/// Whether a signal can stop a train that goes on to this index of its way, and is shunting from another one on.
pub(super) fn stops(signal: &TrackSignal, next: usize, shunting: Option<usize>) -> bool {
    signal.is_main() || (signal.kind == SignalType::Shunting && shunting.is_some_and(|from| next >= from))
}

/// The part of a path up to the next signal that can stop the train.
fn leg_from<'a>(
    network: &TrackNetwork,
    path: &'a [TrackTravel],
    start: usize,
    shunting: Option<usize>,
) -> &'a [TrackTravel] {
    let ends = |i: &usize| network.signal_at_end(path[*i]).is_some_and(|s| stops(s, i + 1, shunting));
    let last = (start..path.len()).find(ends).unwrap_or(path.len() - 1);
    &path[start..=last]
}
