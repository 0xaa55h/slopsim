//! Follows the track: where the lines begin, what parts stations from them, and which tracks a station has. Names, lists and
//! diagrams of stations are made of it.

use super::{SignalType, TrackSignal};
use crate::math::{Vec2, max_by_key, right_of};
use crate::tracks::{TrackNetwork, TrackTravel};
use rustc_hash::{FxHashMap, FxHashSet};
use std::f32::consts::PI;

/// Track between switches is a numbered track from this length, or if a signal ends it.
const LONG_TRACK: f32 = 100.0;
/// Pieces of track that lie in one line, within so many metres, share a number.
pub const IN_LINE: f32 = 2.5;

/// How a segment lies in its line.
#[derive(Clone, Copy)]
pub struct Course {
    /// Towards the end of the line.
    pub onward: TrackTravel,
    /// Metres from the beginning of the line to the beginning of the segment.
    pub from: f32,
}

/// Track without switches, in the direction of the line.
pub struct Chain {
    pub ways: Vec<TrackTravel>,
    pub from: f32,
    pub to: f32,
    pub middle: Vec2,
    pub has_signal: bool,
    /// An entry signal, or another end of the station, is at one of its ends.
    pub is_outermost: bool,
}

/// Every segment, by its line and by the station or open line it is a part of.
pub struct Lines<'a> {
    network: &'a TrackNetwork,
    pub courses: FxHashMap<i32, Course>,
    pub regions: FxHashMap<i32, usize>,
}

impl<'a> Lines<'a> {
    pub fn of(network: &'a TrackNetwork) -> Self {
        let mut lines = Self { network, courses: FxHashMap::default(), regions: FxHashMap::default() };
        lines.find_courses();
        lines.find_regions();
        lines
    }

    /// Those that have a number.
    pub fn tracks_among(chains: &[Chain]) -> Vec<&Chain> {
        let is_long = |chain: &&Chain| chain.has_signal || chain.to - chain.from >= LONG_TRACK;
        let tracks: Vec<&Chain> = chains.iter().filter(|c| !c.is_outermost).filter(is_long).collect();
        if tracks.is_empty() { chains.iter().filter(|chain| chain.has_signal).collect() } else { tracks }
    }

    /// Follows every line from anywhere on it, and turns it so that it goes to the east.
    fn find_courses(&mut self) {
        let network = self.network;
        for first in network.segments().keys() {
            if self.courses.contains_key(first) {
                continue;
            }
            let mut line: Vec<Course> = Vec::new();
            let mut seen = FxHashSet::from_iter([*first]);
            let mut open = vec![Course { onward: TrackTravel::new(*first, true), from: 0.0 }];
            while let Some(course) = open.pop() {
                let to = course.from + network.length_of(course.onward);
                let after =
                    network.continuations(course.onward).into_iter().map(|next| Course { onward: next, from: to });
                let before = network
                    .continuations(course.onward.reversed())
                    .into_iter()
                    .map(|back| Course { onward: back.reversed(), from: course.from - network.length_of(back) });
                open.extend(after.chain(before).filter(|next| seen.insert(next.onward.segment_id)));
                line.push(course);
            }
            let across = line.iter().fold(Vec2::ZERO, |sum, course| sum + self.span(course.onward));
            // One that goes north or south begins in the north.
            let is_turned = across.x + across.y * 0.01 < 0.0;
            if is_turned {
                for course in &mut line {
                    *course = Course {
                        onward: course.onward.reversed(),
                        from: -course.from - network.length_of(course.onward),
                    };
                }
            }
            let start = line.iter().map(|course| course.from).fold(f32::INFINITY, f32::min);
            let courses = line.into_iter().map(|course| Course { from: course.from - start, ..course });
            self.courses.extend(courses.map(|course| (course.onward.segment_id, course)));
        }
    }

    /// Stations, and the lines between them, which entry and block signals part.
    fn find_regions(&mut self) {
        let network = self.network;
        for first in network.segments().keys() {
            if self.regions.contains_key(first) {
                continue;
            }
            let region = self.regions.len();
            self.regions.insert(*first, region);
            let mut open = vec![*first];
            while let Some(segment) = open.pop() {
                for travel in [TrackTravel::new(segment, true), TrackTravel::new(segment, false)] {
                    if self.is_border(travel) {
                        continue;
                    }
                    for next in network.continuations(travel) {
                        self.regions.entry(next.segment_id).or_insert_with(|| {
                            open.push(next.segment_id);
                            region
                        });
                    }
                }
            }
        }
    }

    /// Whether a station or a block ends at the end of a segment.
    pub fn is_border(&self, travel: TrackTravel) -> bool {
        let signals = self.network.signals_at(self.network.node_at_end(travel).id);
        signals.iter().any(|signal| signal.kind == SignalType::Entry || signal.is_automatic())
    }

    pub fn chains_of(&self, segments: &[i32]) -> Vec<Chain> {
        let network = self.network;
        // The next segment on the same track, unless there is a switch or the station ends.
        let within: FxHashSet<i32> = segments.iter().copied().collect();
        let next = |way: TrackTravel| {
            let next = network.only_continuation(way).filter(|_| !self.is_border(way))?;
            if !within.contains(&next.segment_id) {
                return None;
            }
            network.only_continuation(next.reversed()).map(|_| next)
        };
        let mut chains = Vec::new();
        let mut seen = FxHashSet::default();
        for segment in segments {
            if !seen.insert(*segment) {
                continue;
            }
            let onward = self.courses[segment].onward;
            let mut ways = vec![onward.reversed()];
            while let Some(back) = next(ways[ways.len() - 1]).filter(|back| seen.insert(back.segment_id)) {
                ways.push(back);
            }
            ways.reverse();
            ways.iter_mut().for_each(|way| *way = way.reversed());
            while let Some(on) = next(ways[ways.len() - 1]).filter(|on| seen.insert(on.segment_id)) {
                ways.push(on);
            }
            let length: f32 = ways.iter().map(|way| network.length_of(*way)).sum();
            let from = self.courses[&ways[0].segment_id].from;
            let ends_track = |way: TrackTravel| {
                let signal = network.signal_at_end(way).map(|signal| signal.kind);
                matches!(signal, Some(SignalType::Exit | SignalType::Route | SignalType::EtcsStop))
            };
            chains.push(Chain {
                from,
                to: from + length,
                middle: self.middle_of(&ways, length),
                has_signal: ways.iter().any(|way| ends_track(*way) || ends_track(way.reversed())),
                is_outermost: self.is_border(ways[0].reversed()) || self.is_border(ways[ways.len() - 1]),
                ways,
            });
        }
        chains
    }

    fn middle_of(&self, ways: &[TrackTravel], length: f32) -> Vec2 {
        let mut left = length / 2.0;
        for way in ways {
            let curve = self.network.curve(way.segment_id);
            if left <= curve.length {
                return curve.point_at(way.along(curve.length, left));
            }
            left -= curve.length;
        }
        self.end_of(ways[ways.len() - 1])
    }

    /// The track that most trains take which go straight on from the entry signals. The left one of two.
    pub fn main_track<'c>(&self, segments: &[i32], tracks: &[&'c Chain]) -> &'c Chain {
        let network = self.network;
        let mut passed: FxHashMap<i32, usize> = FxHashMap::default();
        for segment in segments {
            for first in [TrackTravel::new(*segment, true), TrackTravel::new(*segment, false)] {
                let behind = network.signals_at(network.node_at_end(first.reversed()).id);
                let facing = network.signal_at_end(first.reversed()).map(|signal| signal.id);
                if !behind.iter().any(|s| s.kind == SignalType::Entry && Some(s.id) != facing) {
                    continue;
                }
                let (mut seen, mut next) = (FxHashSet::default(), Some(first));
                while let Some(way) = next.filter(|way| seen.insert(way.segment_id)) {
                    *passed.entry(way.segment_id).or_default() += 1;
                    let goes_on = !network.signal_at_end(way).is_some_and(TrackSignal::is_main);
                    next = if goes_on { self.straight_on(way) } else { None };
                }
            }
        }
        let trains = |track: &Chain| track.ways.iter().filter_map(|way| passed.get(&way.segment_id)).max().copied();
        let most = tracks.iter().map(|track| trains(track)).max().flatten();
        let mains: Vec<&'c Chain> = tracks.iter().copied().filter(|track| trains(track) == most).collect();
        if most.is_none() {
            let longest = mains.into_iter().max_by(|a, b| (a.to - a.from).total_cmp(&(b.to - b.from)));
            return longest.expect("there are tracks");
        }
        let left = |track: &&&Chain| self.beside(mains[0], track);
        mains.iter().min_by(|a, b| left(a).total_cmp(&left(b))).copied().expect("there are tracks")
    }

    /// Metres that the middle of a track is to the right of another one, however that bends.
    pub fn beside(&self, main: &Chain, track: &Chain) -> f32 {
        let nearest = main.ways.iter().map(|way| {
            let curve = self.network.curve(way.segment_id);
            let at = curve.closest_distance(track.middle);
            let heading = curve.heading_at(at) + if way.forward { 0.0 } else { PI };
            let away = track.middle - curve.point_at(at);
            (away.length(), away.dot(right_of(heading)))
        });
        nearest.min_by(|a, b| a.0.total_cmp(&b.0)).expect("a track has segments").1
    }

    pub fn straight_on(&self, way: TrackTravel) -> Option<TrackTravel> {
        max_by_key(self.network.continuations(way), |next| self.network.curve(next.segment_id).radius())
    }

    pub fn end_of(&self, way: TrackTravel) -> Vec2 {
        self.network.node_at_end(way).position
    }

    /// From its beginning to its end.
    pub fn span(&self, way: TrackTravel) -> Vec2 {
        self.end_of(way) - self.end_of(way.reversed())
    }
}
