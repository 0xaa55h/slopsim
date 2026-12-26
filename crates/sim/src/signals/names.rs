//! Names signals and tracks the way SŽ D1 does (articles 50, 87, 89, 91, 94, 101 and 215). The beginning of every line is its
//! western end. What the player or the map has named keeps that name.

use super::lines::{Chain, IN_LINE, Lines};
use super::{SignalType, TrackSignal};
use crate::math::{Vec2, right_of};
use crate::tracks::{TrackNetwork, TrackTravel};
use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;

/// A name that somebody gave to a track or a station by a place on it, whatever becomes of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NamedPlace {
    pub name: String,
    pub place: Vec2,
}

/// The longest one that fits on a plate.
pub const LONGEST_SIGNAL_NAME: usize = 8;

/// Metres from a named place within which its track is.
const NAMED_WITHIN: f32 = 3.0;
/// Signals nearer to each other than this along the track stand side by side.
const SIDE_BY_SIDE: f32 = 5.0;

/// The names of everything on a network.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    signals: BTreeMap<i32, String>,
    tracks: FxHashMap<i32, String>,
}

impl Names {
    pub fn of(network: &TrackNetwork) -> Self {
        Namer::new(network).name_all()
    }

    /// None for boards, and for what has no place in the order of names.
    pub fn signal(&self, id: i32) -> Option<&str> {
        self.signals.get(&id).map(String::as_str)
    }

    /// The number of the station track that a segment belongs to, if it has one.
    pub fn track(&self, segment_id: i32) -> Option<&str> {
        self.tracks.get(&segment_id).map(String::as_str)
    }
}

/// A signal, how trains come to it and where it stands in its line.
struct Post<'a> {
    signal: &'a TrackSignal,
    arrival: TrackTravel,
    is_onward: bool,
    at: f32,
    place: Vec2,
    region: usize,
}

struct Namer<'a> {
    network: &'a TrackNetwork,
    lines: Lines<'a>,
    /// Segments under the places of given names.
    given: Vec<(i32, &'a str)>,
    names: Names,
}

impl<'a> Namer<'a> {
    fn new(network: &'a TrackNetwork) -> Self {
        let segment_at = |named: &'a NamedPlace| {
            network.find(named.place, NAMED_WITHIN).map(|place| (place.segment_id, named.name.as_str()))
        };
        let given = network.track_names().iter().filter_map(segment_at).collect();
        Self { network, lines: Lines::of(network), given, names: Names::default() }
    }

    fn name_all(mut self) -> Names {
        let mut regions: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
        for segment in self.network.segments().keys() {
            regions.entry(self.lines.regions[segment]).or_default().push(*segment);
        }
        for segments in regions.values() {
            self.name_tracks(segments);
        }
        self.name_signals();
        self.names
    }

    fn name_tracks(&mut self, segments: &[i32]) {
        let chains = self.lines.chains_of(segments);
        if self.keep_given_names(&chains) {
            return;
        }
        // Without a switch or a signal of a station it is open line.
        if !chains.iter().any(|chain| chain.has_signal) && chains.len() < 2 {
            return;
        }
        let tracks = Lines::tracks_among(&chains);
        if tracks.is_empty() {
            return;
        }
        let main = self.lines.main_track(segments, &tracks);
        let mut placed: Vec<(f32, &Chain)> =
            tracks.iter().map(|track| (self.lines.beside(main, track), *track)).collect();
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Those in one line, one after another.
        let mut rows: Vec<Vec<(f32, &Chain)>> = Vec::new();
        for (at, track) in placed {
            let fits = |row: &&mut Vec<(f32, &Chain)>| {
                row.iter().all(|(other_at, other)| {
                    at - other_at < IN_LINE && (track.from >= other.to - 1.0 || track.to <= other.from + 1.0)
                })
            };
            match rows.last_mut().filter(fits) {
                Some(row) => row.push((at, track)),
                None => rows.push(vec![(at, track)]),
            }
        }
        let is_main = |row: &Vec<(f32, &Chain)>| row.iter().any(|(_, track)| std::ptr::eq(*track, main));
        let first = rows.iter().position(is_main).expect("it is one of them");
        for (i, mut row) in rows.into_iter().enumerate() {
            // Odd to the left, even to the right.
            let number = if i > first { 2 * (i - first) } else { 2 * (first - i) + 1 };
            row.sort_by(|a, b| a.1.from.total_cmp(&b.1.from));
            let is_divided = row.len() > 1;
            for (part, (_, track)) in row.into_iter().enumerate() {
                let name = if is_divided { format!("{number}{}", letter(part)) } else { number.to_string() };
                self.names.tracks.extend(track.ways.iter().map(|way| (way.segment_id, name.clone())));
            }
        }
    }

    /// Whether there are any on this track.
    fn keep_given_names(&mut self, chains: &[Chain]) -> bool {
        let mut is_any = false;
        for (segment, name) in &self.given {
            let Some(chain) = chains.iter().find(|c| c.ways.iter().any(|w| w.segment_id == *segment)) else {
                continue;
            };
            is_any = true;
            // Signals divide a track into parts with names of their own.
            let at = chain.ways.iter().position(|w| w.segment_id == *segment).expect("it is on this one");
            let ends = |way: TrackTravel| {
                let signals = self.network.signals_at(self.network.node_at_end(way).id);
                signals.iter().any(TrackSignal::is_main)
            };
            let from = chain.ways[..at].iter().rposition(|way| ends(*way)).map_or(0, |i| i + 1);
            let to = chain.ways[at..].iter().position(|way| ends(*way)).map_or(chain.ways.len(), |i| at + i + 1);
            let part = chain.ways[from..to].iter().map(|way| (way.segment_id, (*name).to_owned()));
            self.names.tracks.extend(part);
        }
        is_any
    }

    fn name_signals(&mut self) {
        let network = self.network;
        let given = network.signal_names();
        let posts = self.posts();
        let mut groups: BTreeMap<(usize, String), Vec<&Post>> = BTreeMap::new();
        let mut numbered: BTreeMap<(usize, &str), Vec<&Post>> = BTreeMap::new();
        for post in &posts {
            if let Some(name) = given.get(&post.signal.id) {
                self.names.signals.insert(post.signal.id, name.clone());
            } else if let Some(name) = self.name_of(post) {
                groups.entry((post.region, name)).or_default().push(post);
            } else if post.signal.kind == SignalType::Shunting {
                numbered.entry((post.region, "Se")).or_default().push(post);
            } else if post.signal.kind == SignalType::EtcsLocation {
                numbered.entry((post.region, "E-")).or_default().push(post);
            }
        }
        for ((_, name), group) in groups {
            self.tell_apart(&name, group);
        }
        for ((region, prefix), group) in numbered {
            let taken: BTreeSet<&str> = posts
                .iter()
                .filter(|post| post.region == region)
                .filter_map(|post| given.get(&post.signal.id).map(String::as_str))
                .collect();
            let names: Vec<_> = (1..)
                .map(|i| format!("{prefix}{i}"))
                .filter(|n| !taken.contains(n.as_str()))
                .take(group.len())
                .collect();
            let ids = in_order(group).into_iter().map(|post| post.signal.id);
            self.names.signals.extend(ids.zip(names));
        }
        self.name_distant_signals(&posts);
    }

    fn posts(&self) -> Vec<Post<'a>> {
        let network = self.network;
        let mut posts = BTreeMap::new();
        for course in self.lines.courses.values() {
            for (arrival, is_onward) in [(course.onward, true), (course.onward.reversed(), false)] {
                let Some(signal) = network.signal_at_end(arrival).filter(|signal| !signal.kind.is_speed_board()) else {
                    continue;
                };
                let at = course.from + if is_onward { network.length_of(arrival) } else { 0.0 };
                let enters = signal.kind == SignalType::Entry;
                let inside = if enters { network.departures(signal).first().copied() } else { None };
                let region = self.lines.regions[&inside.unwrap_or(arrival).segment_id];
                let place = self.lines.end_of(arrival);
                let post = Post { signal, arrival, is_onward, at, place, region };
                // Two tracks may lead to one signal. It must not depend on chance which of them counts.
                let known = posts.entry(signal.id).or_insert(post);
                if arrival < known.arrival {
                    *known = Post { signal, arrival, is_onward, at, place, region };
                }
            }
        }
        posts.into_values().collect()
    }

    /// What a signal is called if no other has the same name.
    fn name_of(&self, post: &Post) -> Option<String> {
        let side = if post.is_onward { "L" } else { "S" };
        let hundreds = || {
            let hundreds = post.at / 100.0;
            // Odd towards the end of the line, even back.
            if post.is_onward {
                2 * ((hundreds - 1.0) / 2.0).round() as i32 + 1
            } else {
                2 * (hundreds / 2.0).round() as i32
            }
        };
        Some(match post.signal.kind {
            SignalType::Entry => side.into(),
            SignalType::Exit | SignalType::EtcsStop => format!("{side}{}", self.tracks_before(post)),
            SignalType::Route => format!("{side}c{}", self.tracks_before(post)),
            SignalType::Block => hundreds().to_string(),
            SignalType::EtcsBlock => format!("{side}o-{}", hundreds()),
            _ => return None,
        })
    }

    /// The number of the track that leads to a signal, or of the outermost ones if there are several.
    fn tracks_before(&self, post: &Post) -> String {
        let network = self.network;
        let mut found: Vec<(f32, &str)> = Vec::new();
        let mut seen = FxHashSet::default();
        let mut open = vec![post.arrival];
        let ahead = network.heading_of(post.signal);
        while let Some(way) = open.pop() {
            if !seen.insert(way) || self.lines.regions[&way.segment_id] != post.region {
                continue;
            }
            if let Some(name) = self.names.track(way.segment_id) {
                found.push(((self.lines.end_of(way.reversed()) - post.place).dot(right_of(ahead)), name));
                continue;
            }
            for back in network.continuations(way.reversed()) {
                if !network.signal_at_end(back.reversed()).is_some_and(TrackSignal::is_main) {
                    open.push(back.reversed());
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        match found[..] {
            [] => String::new(),
            [(_, only)] => only.into(),
            [(_, first), .., (_, last)] => format!("{first}-{last}"),
        }
    }

    /// Gives a name to signals of one station that would all have the same one.
    fn tell_apart(&mut self, name: &str, group: Vec<&Post>) {
        if let [only] = group[..] {
            self.names.signals.insert(only.signal.id, name.into());
            return;
        }
        let kind = group[0].signal.kind;
        let is_line = kind == SignalType::Entry || group[0].signal.is_automatic();
        if !is_line {
            let mut group = group;
            group.sort_by(|a, b| a.at.total_cmp(&b.at));
            let names = group.iter().enumerate().map(|(i, post)| (post.signal.id, format!("{name}{}", letter(i))));
            self.names.signals.extend(names);
            return;
        }
        // Lines from different stations have the first letter of those.
        let letters: Vec<_> = group.iter().map(|post| self.neighbour_of(post)).collect();
        let is_told = kind == SignalType::Entry
            && letters.iter().all(Option::is_some)
            && letters.iter().collect::<BTreeSet<_>>().len() == letters.len();
        if is_told {
            let names =
                group.iter().zip(&letters).map(|(p, l)| (p.signal.id, format!("{}{name}", l.unwrap_or_default())));
            self.names.signals.extend(names);
            return;
        }
        let gap = if kind == SignalType::Block { "-" } else { "" };
        let mut group = group;
        let ahead = self.network.heading_of(group[0].signal) + if group[0].is_onward { 0.0 } else { PI };
        let right = right_of(ahead);
        group.sort_by(|a, b| a.place.dot(right).total_cmp(&b.place.dot(right)));
        let names = group.iter().enumerate().map(|(i, post)| (post.signal.id, format!("{}{gap}{name}", i + 1)));
        self.names.signals.extend(names);
    }

    /// The first letter of the station that trains come from to an entry signal.
    fn neighbour_of(&self, post: &Post) -> Option<char> {
        let network = self.network;
        let mut seen = FxHashSet::default();
        let mut way = post.arrival.reversed();
        while seen.insert(way.segment_id) {
            if self.lines.regions[&way.segment_id] != self.lines.regions[&post.arrival.segment_id]
                && let Some(station) = self.station_in(self.lines.regions[&way.segment_id])
            {
                return station.chars().next();
            }
            way = network.continuations(way).first().copied()?;
        }
        None
    }

    fn station_in(&self, region: usize) -> Option<&str> {
        let network = self.network;
        let platform = network.platforms().values().find(|platform| {
            let curve = platform.path()[platform.path().len() / 2];
            let track = network.find(curve.point_at(curve.length / 2.0), 1.0);
            track.is_some_and(|track| self.lines.regions[&track.segment_id] == region)
        })?;
        Some(&network.stations().get(&platform.station_id)?.name)
    }

    /// Distant signals are called after the main signal they belong to.
    fn name_distant_signals(&mut self, posts: &[Post]) {
        let network = self.network;
        let mut repeaters: BTreeMap<i32, Vec<(f32, i32)>> = BTreeMap::new();
        for post in posts {
            let is_distant = post.signal.kind == SignalType::Distant;
            if !is_distant && post.signal.kind != SignalType::Repeater
                || self.names.signals.contains_key(&post.signal.id)
            {
                continue;
            }
            let mut way = network.departures(post.signal).first().copied();
            let (mut seen, mut away) = (FxHashSet::default(), 0.0);
            while let Some(on) = way.filter(|on| seen.insert(on.segment_id)) {
                away += network.length_of(on);
                if let Some(main) = network.signal_at_end(on).filter(|signal| signal.is_main()) {
                    if !is_distant {
                        repeaters.entry(main.id).or_default().push((away, post.signal.id));
                    } else if let Some(name) = self.names.signals.get(&main.id) {
                        self.names.signals.insert(post.signal.id, format!("Př{name}"));
                    }
                    break;
                }
                way = self.lines.straight_on(on);
            }
        }
        for (main, mut group) in repeaters {
            let Some(name) = self.names.signals.get(&main).cloned() else {
                continue;
            };
            group.sort_by(|a, b| a.0.total_cmp(&b.0));
            let is_only = group.len() == 1;
            for (i, (_, id)) in group.into_iter().enumerate() {
                let order = if is_only { String::new() } else { roman(i + 1) };
                self.names.signals.insert(id, format!("{order}OPř{name}"));
            }
        }
    }
}

/// From the beginning of the line to its end, and from left to right where they stand side by side.
fn in_order<'a, 'b>(mut group: Vec<&'b Post<'a>>) -> Vec<&'b Post<'a>> {
    group.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut ordered = Vec::new();
    while !group.is_empty() {
        let beside = group.iter().take_while(|post| post.at - group[0].at < SIDE_BY_SIDE).count();
        let mut row: Vec<_> = group.drain(..beside).collect();
        row.sort_by(|a, b| a.place.y.total_cmp(&b.place.y));
        ordered.extend(row);
    }
    ordered
}

fn letter(i: usize) -> char {
    (b'a' + (i % 26) as u8) as char
}

fn roman(number: usize) -> String {
    ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"].get(number - 1).map_or(number.to_string(), |r| (*r).into())
}
