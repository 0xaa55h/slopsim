//! What a train is to do after its trip: further points to go to, one after another.

use super::{Destination, Fleet, StopPoint, Train, TrainStep, TripKind, TripPlan};
use crate::signals::{SignalType, TrackSignal};
use crate::tracks::TrackTravel;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::slice;

/// Metres past a switch or a signal at which a train has cleared it.
const PAST: f32 = 1.0;
/// A signal for the way back that is not further than this from the switch is passed as well.
const SIGNAL_WITHIN: f32 = 60.0;
/// How many pieces of track are looked at for a place to move on to, and how many places are tried.
const MOST_PIECES: usize = 64;
const MOST_PLACES: usize = 4;

/// A point a train goes to once it has been to the one before.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Order {
    pub destination: Destination,
    pub kind: TripKind,
}

impl Order {
    fn of(plan: &TripPlan) -> Self {
        Self { destination: plan.destination.clone(), kind: plan.kind }
    }
}

/// The way to one more point, after all a train has been told already.
#[derive(Clone, Debug, PartialEq)]
pub struct NextPlan {
    /// The way to the point before it, if that has to be further on for the train to clear a switch.
    pub before: Option<TripPlan>,
    /// Metres it is further on.
    pub moves_on: f32,
    pub plan: TripPlan,
}

impl From<TripPlan> for NextPlan {
    fn from(plan: TripPlan) -> Self {
        Self { before: None, moves_on: 0.0, plan }
    }
}

/// What a train does before it goes to a new point.
struct Before {
    /// The train at the start of the last thing it does, and at its end.
    start: Train,
    end: Train,
    kind: Option<TripKind>,
    /// All track it uses until then.
    used: HashSet<i32>,
}

impl Fleet {
    /// The way to a point after those the train has been given. Without a kind it is the usual one.
    pub fn plan_next(&self, id: i32, destination: &Destination, kind: Option<TripKind>) -> NextPlan {
        self.plan_after(id, destination, |train, used| self.plan_from(train, used, destination, kind))
    }

    /// The same to another train, to couple to it.
    pub fn plan_next_coupling(&self, id: i32, other: i32) -> NextPlan {
        let destination = self.ends_of(other);
        self.plan_after(id, &destination, |train, used| self.plan_coupling_from(train, used, other))
    }

    /// Tells a train to go on to a point. It sets off at once if it has nothing else to do.
    pub fn send_next(&mut self, id: i32, next: &NextPlan) -> bool {
        if !next.plan.is_valid() {
            return false;
        }
        let train = self.train(id);
        let is_going = train.trip().is_some_and(|trip| !trip.is_cancelled);
        let mut orders = if is_going { train.orders.clone() } else { Vec::new() };
        let mut now = None;
        if let Some(before) = &next.before {
            match orders.last_mut() {
                Some(last) => *last = Order::of(before),
                None => now = Some(before.clone()),
            }
        }
        if is_going || now.is_some() {
            orders.push(Order::of(&next.plan));
        } else {
            now = Some(next.plan.clone());
        }
        if let Some(plan) = now {
            self.set_out(id, &plan);
        }
        let train = self.train_mut(id);
        train.orders = orders;
        train.is_spare = false;
        self.put_aside(id);
        true
    }

    /// The ways to the points a train goes to after its trip.
    pub fn plan_orders(&self, id: i32) -> Vec<TripPlan> {
        let mut plans = Vec::new();
        self.play_orders(self.train(id), |plan| plans.push(plan));
        plans
    }

    /// Lets a train that has reached its destination go on to the next point.
    pub(super) fn go_on(&mut self, id: i32) {
        while !self.train(id).orders.is_empty() {
            let order = self.train_mut(id).orders.remove(0);
            if self.train(id).is_spare {
                self.train_mut(id).orders.clear();
                return self.shunt_on(id, &order.destination);
            }
            let plan = self.plan_order(self.train(id), &HashSet::new(), &order);
            if plan.is_valid() {
                self.set_out(id, &plan);
                return;
            }
            if plan.is_there() {
                continue;
            }
            let train = self.train_mut(id);
            train.orders.clear();
            train.notice = Some(format!("K dalšímu bodu nejede. {}", plan.problem.unwrap_or_default()));
        }
    }

    fn plan_order(&self, train: &Train, used: &HashSet<i32>, order: &Order) -> TripPlan {
        match order.destination.couple_to {
            Some(other) => self.plan_coupling_again(train, used, other, &order.destination),
            None => self.plan_from(train, used, &order.destination, Some(order.kind)),
        }
    }

    /// Goes through all a train has been told. None if there is no way to one of the points any more.
    fn play_orders(&self, train: &Train, mut tell: impl FnMut(TripPlan)) -> Option<Before> {
        let used = train.segments().collect();
        let mut before = Before { start: train.clone(), end: train.clone(), kind: None, used };
        let Some(trip) = train.trip().filter(|trip| !trip.is_cancelled) else {
            return Some(before);
        };
        before.used.extend(trip.path.iter().map(|t| t.segment_id));
        before.end = self.after(train, &trip.path, trip.stop, false);
        before.kind = Some(trip.kind);
        for order in &train.orders {
            let plan = self.plan_order(&before.end, &before.used, order);
            let (path, stop, reverses) = (plan.path.clone(), plan.stop, plan.reverses);
            tell(plan);
            if path.is_empty() {
                return None;
            }
            before.used.extend(path.iter().map(|t| t.segment_id));
            let end = self.after(&before.end, &path, stop, reverses);
            before.start = std::mem::replace(&mut before.end, end);
            before.kind = Some(order.kind);
        }
        Some(before)
    }

    /// A train as it will stand at the end of a way.
    pub(super) fn after(&self, train: &Train, path: &[TrackTravel], stop: f32, reverses: bool) -> Train {
        let mut train = train.clone();
        (train.trip, train.speed, train.brakes) = (None, 0.0, 0.0);
        train.orders.clear();
        if reverses {
            self.reverse(&mut train);
        }
        train.steps.extend(path.iter().skip(1).map(|travel| TrainStep { travel: *travel, limit: 0 }));
        train.front = stop;
        self.trim_tail(&mut train);
        train
    }

    fn plan_after(
        &self,
        id: i32,
        destination: &Destination,
        plan: impl Fn(&Train, &HashSet<i32>) -> TripPlan,
    ) -> NextPlan {
        let refuse = |problem: &str| NextPlan::from(TripPlan::refused(destination.clone(), problem.into()));
        let train = self.train(id);
        let going = train.trip().filter(|trip| !trip.is_cancelled).map(|trip| &trip.destination);
        if going.into_iter().chain(train.orders.iter().map(|o| &o.destination)).any(|to| to.couple_to.is_some()) {
            return refuse("Po zapřažení už další bod přidat nejde");
        }
        let Some(before) = self.play_orders(train, |_| ()) else {
            return refuse("K předchozímu bodu už cesta nevede");
        };
        let direct = plan(&before.end, &before.used);
        // While it is still stopping, it is sent as if it had nothing to do.
        if before.end.speed > 0.0 {
            return NextPlan::from(direct);
        }

        let clearances = self.clearances(&before.end, destination);
        for metres in &clearances {
            for (place, metres) in self.places_ahead(&before.end, *metres) {
                let there = Destination { stops: vec![place], ..Destination::default() };
                let kind = before.kind.unwrap_or(TripKind::Shunting);
                let first = self.plan_from(&before.start, &before.used, &there, Some(kind));
                if !first.is_valid() || first.path.last() != Some(&place.travel) {
                    continue;
                }
                let end = self.after(&before.start, &first.path, first.stop, first.reverses);
                let next = plan(&end, &before.used);
                if next.is_valid() && next.reverses && (!direct.is_valid() || metres + next.length < direct.length) {
                    return NextPlan { before: Some(first), moves_on: metres, plan: next };
                }
            }
        }
        if direct.path.is_empty() && !clearances.is_empty() {
            return refuse("Vlak by stál na výhybce a dál nemá kam popojet");
        }
        NextPlan::from(direct)
    }

    /// How many metres a train has to go on to clear each switch under it that leads back to a destination, the
    /// nearest first. By SŽ D1, article 237 (9), only then it may turn round there. If there is a signal for the
    /// way back near it, the train goes past that if it can.
    fn clearances(&self, train: &Train, destination: &Destination) -> Vec<f32> {
        let network = self.network();
        let mut found = Vec::new();
        // From the train's end to where a step begins.
        let mut along = -self.tail_of(train);
        for pair in train.steps.windows(2) {
            along += self.length_of(pair[0].travel);
            let back = pair[1].travel.reversed();
            if network.continuations(back).len() < 2
                || self.search_goal([back], slice::from_ref(destination), |_| false, f32::INFINITY).is_none()
            {
                continue;
            }
            found.extend(self.signal_back(back).map(|metres| along + metres + PAST));
            found.push(along + PAST);
        }
        found
    }

    /// Metres from a switch to the signal that covers it from the side a segment leads there.
    fn signal_back(&self, back: TrackTravel) -> Option<f32> {
        let network = self.network();
        let is_for_shunting = |s: &TrackSignal| s.is_main() || s.kind == SignalType::Shunting;
        let (mut at, mut metres) = (back, 0.0);
        while metres <= SIGNAL_WITHIN {
            if network.signal_at_end(at).is_some_and(is_for_shunting) {
                return Some(metres);
            }
            metres += self.length_of(at);
            let before = network.only_continuation(at.reversed())?.reversed();
            // There is another switch.
            network.only_continuation(before)?;
            at = before;
        }
        None
    }

    /// Where the leading end of a standing train may stop at least so many metres further on, with the metres.
    fn places_ahead(&self, train: &Train, metres: f32) -> Vec<(StopPoint, f32)> {
        let network = self.network();
        let mut places = Vec::new();
        // Each with how far along it the train would be, and how much further on that is.
        let mut open = vec![(train.head(), train.front + metres, metres)];
        for _ in 0..MOST_PIECES {
            let Some((travel, along, metres)) = open.pop() else { break };
            let is_first = travel == train.head();
            let from = if is_first { train.front } else { 0.0 };
            if self.find_train_on(travel, from, train.id).is_some() || (!is_first && self.is_dark(train, travel)) {
                continue;
            }
            let curve = network.curve(travel.segment_id);
            let onward = network.continuations(travel);
            let is_end = onward.is_empty() || network.signal_at_end(travel).is_some_and(TrackSignal::is_main);
            let room = curve.length - if is_end { self.stop_before(travel, train.length()) } else { 0.0 };
            if along <= room && !self.is_fouling(travel, along) {
                let point = curve.point_at(travel.along(curve.length, along));
                places.push((StopPoint { travel, point }, metres));
                if places.len() == MOST_PLACES {
                    break;
                }
                continue;
            }
            // As the switches lie first, which is looked at last in this list.
            let lying = self.control().next_on(travel);
            let next = (along - curve.length).max(PAST);
            let further = metres + next - (along - curve.length);
            open.extend(onward.iter().filter(|t| Some(**t) != lying).map(|t| (*t, next, further)));
            open.extend(lying.map(|t| (t, next, further)));
        }
        places
    }
}
