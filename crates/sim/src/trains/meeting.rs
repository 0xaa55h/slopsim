//! Keeps trains that come towards each other from blocking each other for good. Before one goes on to its next signal,
//! the rest of all trips is played through, a whole leg at a time: it must not take the way from a train that would have
//! arrived without that.

use super::dispatcher::stops;
use super::timetable::Leg;
use super::{Destination, Fleet, Train, Trip};
use crate::math::sum;
use crate::tracks::TrackTravel;
use std::collections::{BTreeSet, HashSet};
use std::{iter, slice};

// How much longer another way may be: this many times, plus metres. The same as for the way around taken track.
pub(super) const DETOUR_FACTOR: f32 = 1.5;
pub(super) const DETOUR_METRES: f32 = 500.0;
/// A train that makes room for others looks for a place on so many ways.
const MOST_WAYS: usize = 5;
/// The same where trains go on by their timetables.
const MOST_ROOMS: usize = 3;
/// How many ways are looked for in all to find out whether they can.
const MOST_LOOKS: usize = 400;

/// A train with all that is known of where it is to go.
#[derive(Clone, Copy)]
struct Journey<'a> {
    train: &'a Train,
    trip: &'a Trip,
    /// Where its trip may end.
    goals: &'a [Destination],
    /// What its timetable has for it after that.
    onward: &'a [Leg],
}

/// A train that stands at the end of a leg, in thought.
#[derive(Clone)]
struct Player<'a> {
    train: &'a Train,
    goals: &'a [Destination],
    /// What is left of its way, from the segment under its leading end.
    path: Vec<TrackTravel>,
    /// Where it can go on from: the segment under its leading end, and the one under the other end if it may turn round.
    starts: Vec<TrackTravel>,
    /// The segments it stands on.
    under: HashSet<i32>,
    longest: f32,
    onward: &'a [Leg],
}

impl Fleet {
    /// The train to wait for before going on from the end of this index of the path to the end of a later one, or none
    /// if there is no need to wait.
    pub(super) fn find_oncoming(&self, train: &Train, trip: &Trip, at: usize, to: usize) -> Option<i32> {
        let ahead: HashSet<TrackTravel> = trip.path[at..].iter().map(|t| t.reversed()).collect();
        let others: Vec<Journey> =
            self.trains().values().filter(|other| other.id != train.id).filter_map(journey_of).collect();
        let is_oncoming = |other: &&Journey| other.paths().flatten().any(|t| ahead.contains(t));
        let oncoming = others.iter().find(is_oncoming)?.train.id;
        let own = Journey { train, trip, goals: goals_of(train, trip), onward: legs_of(train) };

        // Those that share no track with them, not even through others, do not matter. One that has nearly arrived may
        // still have its end on a switch.
        let mut shared: HashSet<i32> = own.paths().flatten().map(|t| t.segment_id).collect();
        let mut group = Vec::new();
        let mut rest = others;
        loop {
            let (near, far): (Vec<_>, Vec<_>) =
                rest.into_iter().partition(|other| self.uses(other).any(|id| shared.contains(&id)));
            rest = far;
            if near.is_empty() {
                break;
            }
            shared.extend(near.iter().flat_map(|other| self.uses(other)));
            group.extend(near);
        }

        let mut players: Vec<Player> =
            group.iter().map(|other| self.player(*other, self.cleared_to(other.trip))).collect();
        players.push(self.player(own, at));
        let ids: HashSet<i32> = players.iter().map(|p| p.train.id).collect();
        let fixed: HashSet<i32> = self
            .trains()
            .values()
            .filter(|t| t.id != train.id && !ids.contains(&t.id))
            .flat_map(|t| t.segments().chain(self.control().fouled_by(t.id)))
            .collect();

        let last = players.len() - 1;
        if players.iter().any(|player| !player.onward.is_empty() || self.is_leaving_map(player.train)) {
            // There is more to come after these trips, and those that go on by a timetable do not stay in the way.
            let mut later = players.clone();
            later[last] = self.player(own, to);
            // It is the first one to go on.
            later.rotate_right(1);
            if self.solve(&later, &fixed) {
                return None;
            }
            if self.solve(&players, &fixed) {
                return Some(oncoming);
            }
        }
        let before = self.play(players.clone(), &fixed);
        players[last] = self.player(own, to);
        let is_harmless = self.is_harmless(&players, last, &players[last].under, &fixed);
        let after = self.play(players, &fixed);
        // If it cannot arrive either way, its own station is the better place to wait.
        let arrives = after.iter().any(|(id, _)| *id == train.id);
        let may_go = before.is_subset(&after) && (arrives || is_harmless);
        (!may_go).then(|| before.difference(&after).map(|(id, _)| *id).find(|id| *id != train.id).unwrap_or(oncoming))
    }

    /// All that a train still needs or is in the way of.
    fn uses<'a>(&'a self, journey: &Journey<'a>) -> impl Iterator<Item = i32> + use<'a> {
        let here = journey.train.segments().chain(self.control().fouled_by(journey.train.id));
        journey.paths().flatten().map(|t| t.segment_id).chain(here)
    }

    fn player<'a>(&self, journey: Journey<'a>, at: usize) -> Player<'a> {
        let Journey { train, trip, goals, onward } = journey;
        let own = train.segments().collect();
        Player {
            train,
            goals,
            path: trip.path[at..].to_vec(),
            starts: vec![trip.path[at]],
            under: if at == 0 { own } else { self.under(train, &trip.path[..=at], &own) },
            longest: self.longest(&trip.path[at..]),
            onward,
        }
    }

    /// How long another way may be than this one.
    fn longest(&self, path: &[TrackTravel]) -> f32 {
        sum(path.iter().map(|t| self.length_of(*t))) * DETOUR_FACTOR + DETOUR_METRES
    }

    /// The index in its path up to which nothing stops a train any more.
    fn cleared_to(&self, trip: &Trip) -> usize {
        if !trip.is_started {
            return 0;
        }
        let shunting = self.shunting_part(trip);
        let is_end = |i: &usize| {
            let signal = self.network().signal_at_end(trip.path[*i]);
            signal.is_some_and(|s| stops(s, i + 1, shunting) && !self.is_clear(trip, s, i + 1))
        };
        let last = trip.path.len() - 1;
        (0..last).find(is_end).unwrap_or(last)
    }

    /// The segments under a train whose leading end is at the end of a way, on which it came from where it stood.
    pub(super) fn under(&self, train: &Train, way: &[TrackTravel], before: &HashSet<i32>) -> HashSet<i32> {
        let mut under = HashSet::new();
        let mut left = train.length();
        for travel in way.iter().rev() {
            under.insert(travel.segment_id);
            left -= self.length_of(*travel);
            if left <= 0.0 {
                return under;
            }
        }
        under.extend(before);
        under
    }

    /// The trains that arrive if they go on one after another, as far as each can. Each with the number of legs it still
    /// has before it then.
    fn play(&self, mut players: Vec<Player>, fixed: &HashSet<i32>) -> BTreeSet<(i32, usize)> {
        let mut arrived = BTreeSet::new();
        let mut fixed = fixed.clone();
        loop {
            let mut last_choice = None;
            let mut chosen = None;
            for i in 0..players.len() {
                let taken = taken(&players, i, &fixed);
                let Some(way) = self.way_of(&players[i], &taken) else { continue };
                let under = self.under(players[i].train, &way, &players[i].under);
                if self.is_harmless(&players, i, &under, &fixed) {
                    chosen = Some((i, way, under));
                    break;
                }
                last_choice.get_or_insert((i, way, under));
            }
            // Where none can go on to its end, one may still make room.
            if chosen.is_none() && self.make_room(&mut players, &fixed) {
                continue;
            }
            let Some((i, way, under)) = chosen.or(last_choice) else {
                return arrived;
            };
            let player = players.remove(i);
            arrived.insert((player.train.id, player.onward.len()));
            if player.onward.is_empty() && legs_of(player.train).is_empty() && !self.is_leaving_map(player.train) {
                fixed.extend(under);
            } else {
                // By its timetable it goes on, though it may not be known yet when and how.
                players.extend(self.after_leg(player, &way, under));
            }
        }
    }

    /// Where a train may go on from at the end of a way, ahead or back.
    fn starts(&self, train: &Train, way: &[TrackTravel]) -> Vec<TrackTravel> {
        let mut left = train.length();
        let rear = way.iter().rev().find(|travel| {
            left -= self.length_of(**travel);
            left <= 0.0
        });
        vec![way[way.len() - 1], rear.unwrap_or(&way[0]).reversed()]
    }

    /// Whether there is an order in which all trains get everywhere they are to go. It gives up after so many looks for a
    /// way, and takes that for a no.
    fn solve(&self, players: &[Player], fixed: &HashSet<i32>) -> bool {
        let mut looks = 0;
        let mut seen = HashSet::new();
        // The states to go on from, the most promising last.
        let mut open = vec![players.to_vec()];
        while let Some(players) = open.pop() {
            if players.is_empty() {
                return true;
            }
            let mut state: Vec<_> =
                players.iter().map(|p| (p.train.id, p.onward.len(), p.path[0], p.starts[0])).collect();
            state.sort_unstable_by_key(|(id, ..)| *id);
            if !seen.insert(state) {
                continue;
            }
            let (mut arriving, mut nearer) = (Vec::new(), Vec::new());
            for i in 0..players.len() {
                if looks >= MOST_LOOKS {
                    return false;
                }
                looks += 1;
                let taken = taken(&players, i, fixed);
                if let Some(way) = self.way_of(&players[i], &taken) {
                    let mut players = players.clone();
                    let player = players.remove(i);
                    let under = self.under(player.train, &way, &player.under);
                    // Next it is the turn of the others.
                    players.extend(self.after_leg(player, &way, under));
                    arriving.push(players);
                    continue;
                }
                let (rooms, looked) = self.rooms(&players, i, fixed, &taken);
                looks += looked;
                for (way, to) in rooms {
                    let mut players = players.clone();
                    let mut player = players.remove(i);
                    player.under = self.under(player.train, &way[..=to], &player.under);
                    (player.path, player.starts) = (way[to..].to_vec(), vec![way[to]]);
                    players.push(player);
                    nearer.push(players);
                }
            }
            open.extend(nearer.into_iter().rev());
            open.extend(arriving.into_iter().rev());
        }
        false
    }

    /// The ways of a train that cannot arrive past signals where it can wait, with the index of that, and how often it
    /// looked.
    fn rooms(
        &self,
        players: &[Player],
        i: usize,
        fixed: &HashSet<i32>,
        taken: &HashSet<i32>,
    ) -> (Vec<(Vec<TrackTravel>, usize)>, usize) {
        let mut rooms: Vec<(Vec<TrackTravel>, usize)> = Vec::new();
        let mut avoided = fixed.clone();
        for looked in 1..=MOST_ROOMS {
            let Some(way) = self.way_of(&players[i], &avoided) else { return (rooms, looked) };
            let free = way.iter().skip(1).take_while(|t| !taken.contains(&t.segment_id)).count();
            let is_place = |to: &usize| self.network().signal_at_end(way[*to]).is_some_and(|s| s.is_main());
            let is_known = |to: &usize| rooms.iter().any(|(room, at)| room[*at] == way[*to]);
            let place = (1..=free).rev().find(is_place).filter(|to| !is_known(to));
            rooms.extend(place.map(|to| (way.clone(), to)));
            let met = way.get(free + 1).and_then(|t| {
                let is_there = |(j, other): &(usize, &Player)| *j != i && other.under.contains(&t.segment_id);
                players.iter().enumerate().find(is_there)
            });
            let Some((_, met)) = met else { return (rooms, looked) };
            avoided.extend(&met.under);
        }
        (rooms, MOST_ROOMS)
    }

    /// A train at the end of one leg, about to begin the next one. None if that was the last.
    fn after_leg<'a>(&self, player: Player<'a>, way: &[TrackTravel], under: HashSet<i32>) -> Option<Player<'a>> {
        let (leg, onward) = player.onward.split_first()?;
        Some(Player {
            goals: &leg.goals,
            path: leg.trip.path.clone(),
            starts: self.starts(player.train, way),
            under,
            longest: self.longest(&leg.trip.path),
            onward,
            ..player
        })
    }

    /// Lets one train go on to a signal where it is in nobody's way.
    fn make_room(&self, players: &mut [Player], fixed: &HashSet<i32>) -> bool {
        for i in 0..players.len() {
            let taken = taken(players, i, fixed);
            let mut avoided = fixed.clone();
            for _ in 0..MOST_WAYS {
                let Some(way) = self.way_of(&players[i], &avoided) else { break };
                let free = way.iter().skip(1).take_while(|t| !taken.contains(&t.segment_id)).count();
                let is_place = |to: &usize| self.network().signal_at_end(way[*to]).is_some_and(|s| s.is_main());
                let mut in_the_way = None;
                for to in (1..=free).rev().filter(is_place) {
                    let under = self.under(players[i].train, &way[..=to], &players[i].under);
                    if self.is_harmless(players, i, &under, fixed) {
                        players[i].path = way[to..].to_vec();
                        players[i].starts = vec![way[to]];
                        players[i].under = under;
                        return true;
                    }
                    in_the_way = Some(way[to].segment_id);
                }
                // There may be a place on another track, or a way around the train that is met first.
                let met = way.get(free + 1).and_then(|t| {
                    let is_there = |(j, other): &(usize, &Player)| *j != i && other.under.contains(&t.segment_id);
                    players.iter().enumerate().find(is_there)
                });
                match (in_the_way, met) {
                    (Some(place), _) => _ = avoided.insert(place),
                    (None, Some((_, met))) => avoided.extend(&met.under),
                    (None, None) => break,
                }
            }
        }
        false
    }

    /// Whether all others still have a way when a train stands here, as far as they have one without it.
    fn is_harmless(&self, players: &[Player], i: usize, under: &HashSet<i32>, fixed: &HashSet<i32>) -> bool {
        let with_it: HashSet<i32> = fixed.union(under).copied().collect();
        players
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .all(|(_, other)| self.way_of(other, &with_it).is_some() || self.way_of(other, fixed).is_none())
    }

    /// The way a train is to go if that is free, or else the shortest free one.
    fn way_of(&self, player: &Player, taken: &HashSet<i32>) -> Option<Vec<TrackTravel>> {
        let target = player.goals.iter().find_map(|goal| goal.couple_to).and_then(|id| self.trains().get(&id));
        let is_free =
            |t: &TrackTravel| !taken.contains(&t.segment_id) || target.is_some_and(|target| target.is_on(t.segment_id));
        if player.starts.contains(&player.path[0]) && player.path[1..].iter().all(is_free) {
            return Some(player.path.clone());
        }
        let found = self.search_goal(
            player.starts.iter().copied(),
            player.goals,
            |t| !player.starts.contains(&t) && (!is_free(&t) || self.is_dark(player.train, t)),
            player.longest,
        )?;
        Some(found.travels)
    }
}

impl<'a> Journey<'a> {
    fn paths(&self) -> impl Iterator<Item = &'a Vec<TrackTravel>> + use<'a> {
        iter::once(&self.trip.path).chain(self.onward.iter().map(|leg| &leg.trip.path))
    }
}

/// What the timetable of a train has for it after its trip, or from where it stands.
fn legs_of(train: &Train) -> &[Leg] {
    train.run.as_ref().map_or(&[], |run| &run.ahead)
}

/// Where a trip may end. By a timetable that may be at any platform.
fn goals_of<'a>(train: &'a Train, trip: &'a Trip) -> &'a [Destination] {
    let goals = train.run.as_ref().map_or(&[][..], |run| &run.goals);
    if goals.is_empty() { slice::from_ref(&trip.destination) } else { goals }
}

/// None for one that stands there for good. One that waits for the time it leaves at does not.
fn journey_of(train: &Train) -> Option<Journey<'_>> {
    let legs = legs_of(train);
    match &train.trip {
        Some(trip) => (!trip.is_cancelled).then(|| Journey { train, trip, goals: goals_of(train, trip), onward: legs }),
        None => legs.split_first().map(|(leg, onward)| Journey { train, trip: &leg.trip, goals: &leg.goals, onward }),
    }
}

/// What is under all trains but one.
fn taken(players: &[Player], except: usize, fixed: &HashSet<i32>) -> HashSet<i32> {
    let others = players.iter().enumerate().filter(|(i, _)| *i != except);
    others.flat_map(|(_, other)| &other.under).chain(fixed).copied().collect()
}
