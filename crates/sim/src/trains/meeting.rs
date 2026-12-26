//! Keeps trains that come towards each other from blocking each other for good. Before one goes on to its next signal,
//! the rest of all trips is played through, a whole leg at a time: it must not take the way from a train that would have
//! arrived without that.

use super::dispatcher::stops;
use super::{Destination, Fleet, Train, Trip};
use crate::math::sum;
use crate::tracks::TrackTravel;
use std::collections::{BTreeSet, HashSet};

// How much longer another way may be: this many times, plus metres. The same as for the way around taken track.
pub(super) const DETOUR_FACTOR: f32 = 1.5;
pub(super) const DETOUR_METRES: f32 = 500.0;
/// A train that makes room for others looks for a place on so many ways.
const MOST_WAYS: usize = 5;

/// A train that stands at the end of a leg, in thought.
#[derive(Clone)]
struct Player<'a> {
    train: &'a Train,
    destination: &'a Destination,
    /// What is left of its way, from the segment under its leading end.
    path: Vec<TrackTravel>,
    /// The segments it stands on.
    under: HashSet<i32>,
    longest: f32,
}

impl Fleet {
    /// The train to wait for before going on from the end of this index of the path to the end of a later one, or none
    /// if there is no need to wait.
    pub(super) fn find_oncoming(&self, train: &Train, trip: &Trip, at: usize, to: usize) -> Option<i32> {
        let ahead: HashSet<TrackTravel> = trip.path[at..].iter().map(|t| t.reversed()).collect();
        let is_moving = |other: &&Train| other.id != train.id && other.trip.as_ref().is_some_and(|t| !t.is_cancelled);
        let others: Vec<(&Train, &Trip)> =
            self.trains().values().filter(is_moving).filter_map(|t| Some((t, t.trip.as_ref()?))).collect();
        let oncoming = others.iter().find(|(_, other)| other.path.iter().any(|t| ahead.contains(t)))?.0.id;

        // Those that share no track with them, not even through others, do not matter. One that has nearly arrived may
        // still have its end on a switch.
        let mut shared: HashSet<i32> = trip.path.iter().map(|t| t.segment_id).collect();
        let mut group = Vec::new();
        let mut rest = others;
        loop {
            let (near, far): (Vec<_>, Vec<_>) =
                rest.into_iter().partition(|(train, trip)| self.uses(train, trip).any(|id| shared.contains(&id)));
            rest = far;
            if near.is_empty() {
                break;
            }
            shared.extend(near.iter().flat_map(|(train, trip)| self.uses(train, trip)));
            group.extend(near);
        }

        let mut players: Vec<Player> =
            group.iter().map(|(other, trip)| self.player(other, trip, self.cleared_to(trip))).collect();
        players.push(self.player(train, trip, at));
        let ids: HashSet<i32> = players.iter().map(|p| p.train.id).collect();
        let fixed: HashSet<i32> = self
            .trains()
            .values()
            .filter(|t| t.id != train.id && !ids.contains(&t.id))
            .flat_map(|t| t.segments().chain(self.control().fouled_by(t.id)))
            .collect();

        let before = self.play(players.clone(), &fixed);
        let own = players.len() - 1;
        players[own] = self.player(train, trip, to);
        let is_harmless = self.is_harmless(&players, own, &players[own].under, &fixed);
        let after = self.play(players, &fixed);
        // If it cannot arrive either way, its own station is the better place to wait.
        let may_go = before.is_subset(&after) && (after.contains(&train.id) || is_harmless);
        (!may_go).then(|| before.difference(&after).copied().find(|id| *id != train.id).unwrap_or(oncoming))
    }

    /// All that a train still needs or is in the way of.
    fn uses<'a>(&'a self, train: &'a Train, trip: &'a Trip) -> impl Iterator<Item = i32> + 'a {
        let here = train.segments().chain(self.control().fouled_by(train.id));
        trip.path.iter().map(|t| t.segment_id).chain(here)
    }

    fn player<'a>(&self, train: &'a Train, trip: &'a Trip, at: usize) -> Player<'a> {
        let left = sum(trip.path[at..].iter().map(|t| self.length_of(*t)));
        let own = train.segments().collect();
        Player {
            train,
            destination: &trip.destination,
            path: trip.path[at..].to_vec(),
            under: if at == 0 { own } else { self.under(train, &trip.path[..=at], &own) },
            longest: left * DETOUR_FACTOR + DETOUR_METRES,
        }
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
    fn under(&self, train: &Train, way: &[TrackTravel], before: &HashSet<i32>) -> HashSet<i32> {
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

    /// The trains that arrive if they go on one after another, as far as each can.
    fn play(&self, mut players: Vec<Player>, fixed: &HashSet<i32>) -> BTreeSet<i32> {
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
                    chosen = Some((i, under));
                    break;
                }
                last_choice.get_or_insert((i, under));
            }
            // Where none can go on to its end, one may still make room.
            if chosen.is_none() && self.make_room(&mut players, &fixed) {
                continue;
            }
            let Some((i, under)) = chosen.or(last_choice) else {
                return arrived;
            };
            arrived.insert(players.remove(i).train.id);
            fixed.extend(under);
        }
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
        let target = player.destination.couple_to.and_then(|id| self.trains().get(&id));
        let is_free =
            |t: &TrackTravel| !taken.contains(&t.segment_id) || target.is_some_and(|target| target.is_on(t.segment_id));
        if player.path[1..].iter().all(is_free) {
            return Some(player.path.clone());
        }
        let first = player.path[0];
        let found = self.search(
            [first],
            |t| self.is_goal(t, player.destination),
            |t| t != first && (!is_free(&t) || self.is_dark(player.train, t)),
        )?;
        (found.length <= player.longest).then_some(found.travels)
    }
}

/// What is under all trains but one.
fn taken(players: &[Player], except: usize, fixed: &HashSet<i32>) -> HashSet<i32> {
    let others = players.iter().enumerate().filter(|(i, _)| *i != except);
    others.flat_map(|(_, other)| &other.under).chain(fixed).copied().collect()
}
