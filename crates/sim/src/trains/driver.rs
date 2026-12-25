//! Moves trains by what the signals, boards and track ahead of them allow.

use super::dispatcher::stops;
use super::power_supply::Gap;
use super::train::SwitchLimit;
use super::{Fleet, Train, TrainStep, Trip};
use crate::signals::{SignalType, TrackSignal, faster, slower};
use crate::tracks::electrification::RUN_UP;
use crate::tracks::{TrackCurve, TrackTravel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Progress {
    Standing,
    Moving,
    Arrived,
}

/// Metres left to a shunting signal, a track end or another train.
const STOP_BEFORE: f32 = 5.0;
/// Metres left to a main signal at stop (SŽ D1, article 103).
const STOP_BEFORE_MAIN: f32 = 10.0;

// In m/s2.
const MOST_ACCELERATION: f32 = 1.0;
const KMH_PER_MS: f32 = 3.6;
/// How many times better trains brake when something suddenly gets in their way.
const EMERGENCY: f32 = 2.0;

// Coupling: slowly towards the other train, and at a walk for the last metres.
const SHUNTING_WITHIN: f32 = 200.0;
const SHUNTING_SPEED: i32 = 40;
const WALK_WITHIN: f32 = 12.0;
// SŽ D1, article 237.
const WALK_SPEED: i32 = 5;

// Rolling resistance slows a train that coasts through a neutral section.
const COASTING: f32 = 0.02;
// More speed than it takes to get through one, in m/s.
const COASTING_MARGIN: f32 = 0.3;
// Too late to stop where there is room to gain speed again, trains still stop just before it.
const STOP_BEFORE_NEUTRAL: f32 = 1.0;

// From how far drivers read the lights of the next signal.
const SIGHT: f32 = 250.0;
// Trains on two tracks that part at a switch are clear of each other this far apart.
const CLEARANCE: f32 = 3.5;
const CLEARANCE_STEP: f32 = 5.0;

/// What a driver sees ahead.
struct Outlook {
    /// Metres the train may still go.
    free: f32,
    /// Its trip ends there.
    is_last: bool,
    /// Metres to where a speed limit begins and the speed in km/h.
    limits: Vec<(f32, i32)>,
}

/// A place before a neutral section where a train has to wait.
struct Hold {
    metres: f32,
    reason: &'static str,
}

impl Fleet {
    /// Lets a train go on for a moment. Adds the segments it comes onto.
    pub(super) fn drive(&self, train: &mut Train, trip: &mut Trip, seconds: f32, entered: &mut Vec<i32>) -> Progress {
        let neutral = self.neutral_ahead(train, &trip.path);
        let Outlook { mut free, mut is_last, limits } = self.look_ahead(train, trip, &neutral);
        if !trip.is_cancelled
            && let Some(hold) = hold_before(train, &neutral, free)
        {
            (free, is_last) = (hold.metres, false);
            if train.speed == 0.0 {
                trip.problem = Some(hold.reason.into());
            }
        }

        let before = train.speed;
        // The most it may have now, how much it has to brake for that, and to what in this moment.
        let (mut allowed, mut needed, mut lowest) = (f32::INFINITY, 0.0_f32, before);
        let own = (0.0, train.allowed_speed());
        let ahead = limits.into_iter().chain([own]).map(|(metres, limit)| (metres, limit as f32 / KMH_PER_MS));
        for (metres, speed) in ahead.chain([(free, 0.0)]) {
            let most = speed_before(metres, speed, train);
            allowed = allowed.min(most);
            // Once it brakes for something, it is faster than this until it is there.
            if before > most {
                let braking = (before * before - speed * speed) / (2.0 * metres.max(0.01));
                needed = needed.max(braking);
                lowest = lowest.min(speed.max(before - braking * seconds));
            }
        }
        // Even then it does not stop where it could not set off again.
        let gives_up = trip.is_cancelled && !is_in(&neutral, train.braking_distance());
        if gives_up {
            needed = needed.max(train.braking());
            lowest = lowest.min((before - train.braking() * seconds).max(0.0));
        }
        train.speed = if needed > 0.0 {
            let bite = train.braking() * seconds / train.brake_delay();
            train.brakes = needed.min(train.braking() * EMERGENCY).min(train.brakes + bite);
            lowest.max(before - train.brakes * seconds)
        } else {
            train.brakes = 0.0;
            let engines = self.available(train);
            if engines.power <= 0.0 {
                (before - COASTING * seconds).max(0.0)
            } else {
                allowed.min(before + acceleration_of(train, engines.power, engines.pull) * seconds)
            }
        };

        let mut metres = (before + train.speed) / 2.0 * seconds;
        let stops = metres >= free - 0.01;
        if stops {
            // Whatever happens, a train never passes the place where it has to stop.
            metres = free.max(0.0);
            train.speed = 0.0;
        }
        if train.speed == 0.0 {
            train.brakes = 0.0;
        }
        if metres > 0.0 {
            self.go(train, trip, metres, entered);
            train.driven += metres;
            train.driving_time += seconds;
        }
        if stops && is_last && !trip.is_cancelled {
            return Progress::Arrived;
        }
        if train.speed == 0.0 && trip.problem.is_none() {
            let is_stuck = is_in(&neutral, 0.0);
            trip.problem = Some(if is_stuck { "Vlak zůstal stát bez proudu" } else { "Čeká na volnou kolej" }.into());
        }
        if metres > 0.0 { Progress::Moving } else { Progress::Standing }
    }

    /// Changes a standing train's direction.
    pub(super) fn reverse(&self, train: &mut Train) {
        train.front = self.length_of(train.rear()) - self.tail_of(train);
        train.steps.reverse();
        for step in &mut train.steps {
            step.travel = step.travel.reversed();
        }
        train.is_reversed = !train.is_reversed;
        self.settle(train);
    }

    /// Finds out the speed allowed where a train stands.
    pub(super) fn settle(&self, train: &mut Train) {
        (train.section_speed, train.is_on_sight) = (0, false);
        train.switches.clear();
        train.line_speed = self.control().line_speed_on(train.head());
        for step in &mut train.steps {
            step.limit = slower(train.line_speed, self.control().speed_on(step.travel));
        }
    }

    /// Finds how far the train may go, and the speed limits on the way.
    fn look_ahead(&self, train: &Train, trip: &Trip, neutral: &[Gap]) -> Outlook {
        let (network, control) = (self.network(), self.control());
        let path = &trip.path;
        let mut limits = Vec::new();
        let mut line = train.line_speed;
        let shunting = self.shunting_part(trip);
        if trip.is_shunting {
            limits.push((0.0, train.shunting_speed()));
        }
        let is_to_couple = trip.destination.couple_to.is_some();
        let mut horizon = train.braking_distance() + 50.0 + if is_to_couple { SHUNTING_WITHIN } else { 0.0 };
        // It has to know what is beyond a neutral section before it comes there.
        if let Some(gap) = neutral.first() {
            horizon = horizon.max(train.braking_distance() + RUN_UP + gap.to + 50.0);
        }
        let mut ahead = self.length_of(path[0]) - train.front;
        let mut i = 0;
        loop {
            let beyond = if i == 0 { train.front } else { 0.0 };
            let start = ahead - self.length_of(path[i]);
            let is_last = i == path.len() - 1;
            if let Some((other, at)) = self.find_train_on(path[i], beyond, train.id) {
                if trip.destination.couple_to == Some(other.id) && is_last {
                    let gap = start + at;
                    limits.push((gap - SHUNTING_WITHIN, SHUNTING_SPEED));
                    limits.push((gap - WALK_WITHIN, WALK_SPEED));
                    return Outlook { free: gap, is_last: true, limits };
                }
                if !is_last || at - STOP_BEFORE < trip.stop {
                    // On sight a train goes as far as there is room.
                    let is_last = (train.is_on_sight || trip.is_shunting) && other.trip.is_none() && !is_to_couple;
                    return Outlook { free: start + at - STOP_BEFORE, is_last, limits };
                }
            }
            if is_last {
                return Outlook { free: start + trip.stop, is_last: true, limits };
            }
            if !trip.is_started {
                let free = if train.speed > 0.0 { ahead - self.stop_before(path[i], train.length()) } else { 0.0 };
                return Outlook { free, is_last: false, limits };
            }

            let next = path[i + 1];
            let signal = network.signal_at_end(path[i]);
            let main = signal.filter(|s| stops(s, i + 1, shunting));
            let is_blocked = main.is_some_and(|s| !self.is_clear(trip, s, i + 1))
                || !control.is_connected(path[i], next)
                || (control.occupied().contains(&next.segment_id) && !train.is_on(next.segment_id));
            if is_blocked {
                return Outlook { free: ahead - self.stop_before(path[i], train.length()), is_last: false, limits };
            }

            if let Some(board) = signal.filter(|s| s.kind == SignalType::SpeedBoard) {
                line = board.speed;
            }
            let mut limit = slower(line, control.speed_on(next));
            if let Some(main) = main {
                limit = slower(limit, control.speed_at(main));
            }
            if limit > 0 {
                limits.push((ahead, limit));
            }
            if shunting == Some(i + 1) {
                limits.push((ahead, train.shunting_speed()));
            }
            if ahead > horizon {
                return Outlook { free: f32::INFINITY, is_last: false, limits };
            }
            ahead += self.length_of(next);
            i += 1;
        }
    }

    /// Metres a train of this length leaves to the end of a segment when it has to stop there. Before a main
    /// signal it goes closer if it would stand on a switch otherwise.
    pub(super) fn stop_before(&self, travel: TrackTravel, length: f32) -> f32 {
        let network = self.network();
        if !network.signal_at_end(travel).is_some_and(TrackSignal::is_main) {
            return STOP_BEFORE;
        }
        let mut room = self.length_of(travel);
        let mut back = travel.reversed();
        while room < length + STOP_BEFORE_MAIN {
            match network.continuations(back)[..] {
                [next] if network.continuations(next.reversed()).len() == 1 => back = next,
                [] => return STOP_BEFORE_MAIN,
                _ => return (room - length).clamp(STOP_BEFORE, STOP_BEFORE_MAIN),
            }
            room += self.length_of(back);
        }
        STOP_BEFORE_MAIN
    }

    fn go(&self, train: &mut Train, trip: &mut Trip, metres: f32, entered: &mut Vec<i32>) {
        train.front += metres;
        let length = train.length();
        for switch in &mut train.switches {
            switch.end -= metres;
        }
        train.switches.retain(|s| s.end > -length);
        while trip.path.len() > 1 && train.front > self.length_of(trip.path[0]) {
            train.front -= self.length_of(trip.path[0]);
            trip.is_shunting = matches!(self.shunting_part(trip), Some(0 | 1));
            let signal = self.network().signal_at_end(trip.path[0]);
            trip.path.remove(0);
            match signal {
                Some(board) if board.kind == SignalType::SpeedBoard => train.line_speed = board.speed,
                Some(main) if main.is_main() => self.pass(train, trip, main),
                _ => {}
            }
            let travel = trip.path[0];
            train.steps.push(TrainStep { travel, limit: slower(train.line_speed, self.control().speed_on(travel)) });
            entered.push(travel.segment_id);
        }
        self.trim_tail(train);
        if train.may_section_rise && train.section_speed > 0 {
            self.look_for_signal(train, trip);
        }
    }

    /// Takes note of the speeds a main signal gives (SŽ D1, articles 102, 113 and 125): the lower
    /// light's for the whole train over the switches behind it, then what the upper one announced if
    /// that is higher. Beyond the last switch of a station only the line's speed holds.
    fn pass(&self, train: &mut Train, trip: &Trip, signal: &TrackSignal) {
        let (network, control) = (self.network(), self.control());
        train.section_speed = 0;
        train.may_section_rise = false;
        train.is_on_sight = control.is_calling_on(signal);
        if trip.is_shunting {
            return;
        }
        let speed = control.speed_at(signal);
        if train.is_on_sight {
            // Up to the next main signal.
            train.section_speed = speed;
            return;
        }
        if speed == 0 {
            return;
        }
        // Where the lower light's speed ends, and the end of the station, metres from the signal.
        let (mut switches, mut border) = (None, None);
        let mut next = None;
        let mut along = 0.0;
        for (i, travel) in trip.path.iter().enumerate() {
            along += self.length_of(*travel);
            next = network.signal_at_end(*travel).filter(|s| s.is_main());
            let Some(onward) = trip.path.get(i + 1).copied().filter(|_| next.is_none()) else {
                break;
            };
            if network.continuations(*travel).len() > 1 {
                switches = Some(along + self.clear_of(*travel, onward));
            } else if network.continuations(onward.reversed()).len() > 1 {
                switches = Some(along);
            }
            if network.signal_at_end(onward.reversed()).is_some_and(|s| s.kind == SignalType::Entry) {
                border = border.or(Some(along));
            }
        }

        let leaves = signal.kind == SignalType::Exit
            && !next.is_some_and(|s| matches!(s.kind, SignalType::Exit | SignalType::Route));
        let Some(end) = switches.or(if leaves { border } else { None }) else {
            train.section_speed = speed;
            return;
        };
        // The train is a little beyond the signal by now.
        train.switches.push(SwitchLimit { speed, end: end - train.front });
        if !leaves {
            (train.section_speed, train.may_section_rise) = (control.speed_beyond_switches(signal), true);
        }
    }

    /// Metres after a switch to where trains on its two legs no longer touch.
    fn clear_of(&self, before: TrackTravel, leg: TrackTravel) -> f32 {
        let network = self.network();
        let others: Vec<&TrackCurve> = network
            .continuations(before)
            .into_iter()
            .filter(|t| t.segment_id != leg.segment_id)
            .map(|t| network.curve(t.segment_id))
            .collect();
        let curve = network.curve(leg.segment_id);
        let mut metres = CLEARANCE_STEP;
        while metres < curve.length {
            let point = curve.point_at(leg.along(curve.length, metres));
            if others.iter().all(|o| o.distance_to(point) >= CLEARANCE) {
                return metres;
            }
            metres += CLEARANCE_STEP;
        }
        curve.length
    }

    /// Lets a train go faster once its driver sees that the next signal allows it.
    fn look_for_signal(&self, train: &mut Train, trip: &Trip) {
        let mut distance = -train.front;
        for (i, travel) in trip.path[..trip.path.len() - 1].iter().enumerate() {
            distance += self.length_of(*travel);
            if distance > SIGHT {
                return;
            }
            let Some(signal) = self.network().signal_at_end(*travel).filter(|s| s.is_main()) else {
                continue;
            };
            let is_white = self.control().route_from(signal.id).is_some_and(|route| route.is_shunting);
            if !is_white && self.is_clear(trip, signal, i + 1) {
                train.section_speed = faster(train.section_speed, self.control().speed_at(signal));
            }
            return;
        }
    }
}

fn is_in(neutral: &[Gap], metres: f32) -> bool {
    neutral.iter().any(|g| g.from < metres && g.to > metres)
}

/// Where a train has to wait before a neutral section, and why: it could not go on beyond
/// it yet, or it is too slow to get through. None if it may go on, or cannot stop any more.
fn hold_before(train: &Train, neutral: &[Gap], free: f32) -> Option<Hold> {
    for gap in neutral {
        if gap.from <= 0.0 {
            continue;
        }
        if free <= gap.from {
            return None;
        }
        let is_shut = free < gap.to;
        let entry = train.speed * train.speed + 2.0 * acceleration_of(train, train.power(), train.pull()) * gap.from;
        let needed = (2.0 * COASTING * (gap.to - gap.from)).sqrt() + COASTING_MARGIN;
        if !is_shut && entry >= needed * needed {
            continue;
        }
        // A train that is braking for this place already is always a little faster than it should be.
        let least = 0.8 * train.braking_distance() - 0.2;
        let mut metres = gap.from - RUN_UP;
        if train.speed == 0.0 {
            metres = metres.max(0.0);
        } else if metres < least {
            metres = gap.from - STOP_BEFORE_NEUTRAL;
        }
        if metres < least {
            continue;
        }
        let reason = if is_shut {
            "Čeká před neutrálním úsekem, až za ním bude volno"
        } else {
            "Do neutrálního úseku se vlak nestihne rozjet"
        };
        return Some(Hold { metres, reason });
    }
    None
}

/// The most speed with which a train that does not brake yet can slow down in time for a place so many metres ahead.
fn speed_before(metres: f32, speed: f32, train: &Train) -> f32 {
    let lost = train.braking() * train.brake_delay() / 2.0;
    let most = (lost * lost + speed * speed + 2.0 * train.braking() * metres.max(0.0)).sqrt() - lost;
    most.max(speed)
}

/// What the engines manage: full pull at first, then ever less as power is what limits them.
fn acceleration_of(train: &Train, power: f32, most: f32) -> f32 {
    let pull = most.min(power / train.speed.max(0.1));
    MOST_ACCELERATION.min(pull / train.mass())
}
