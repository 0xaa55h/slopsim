//! Draws a station the way a dispatcher's panel does: its tracks are straight and lie above each other in their order, ladders
//! are slanted, and lengths are squeezed. The line goes from the left to the right.

use crate::math::{Vec2, ceil_to_int, right_of, vec2};
use crate::signals::Names;
use crate::signals::lines::{Chain, IN_LINE, Lines};
use crate::tracks::{TrackNetwork, TrackTravel};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f32::consts::PI;

/// Between two tracks beside each other. Everything is in pixels of a drawing that is not scaled.
pub const LANE: f32 = 24.0;
/// To the right for each pixel up or down.
const SLANT: f32 = 0.6;
/// Around everything.
const MARGIN: f32 = 26.0;
/// How wide tracks and pieces of ladders are: for each metre, at least and at most.
const TRACK_WIDTH: (f32, f32, f32) = (0.2, 50.0, 160.0);
const PIECE_WIDTH: (f32, f32, f32) = (0.3, 10.0, 50.0);
/// Between two joints that follow each other along the line: for each metre, and at most.
const SQUEEZED: f32 = 0.2;
const MOST_SQUEEZED: f32 = 14.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    pub size: Vec2,
    pub pieces: Vec<Piece>,
    pub signals: Vec<DrawnSignal>,
    pub platforms: Vec<DrawnPlatform>,
    pub names: Vec<DrawnName>,
}

/// One segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub segment_id: i32,
    pub points: Vec<Vec2>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnSignal {
    pub id: i32,
    /// On the track.
    pub at: Vec2,
    /// Whether it is for trains that go to the right.
    pub is_onward: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnPlatform {
    pub id: i32,
    /// On the track.
    pub from: Vec2,
    pub to: Vec2,
    /// 1 if it is below the track, -1 above.
    pub side: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawnName {
    /// Of a track.
    pub name: String,
    pub at: Vec2,
    /// What it can be without covering anything beside it.
    pub width: f32,
}

/// The two ends of a chain, by the numbers of their joints.
fn ends_of(network: &TrackNetwork, chain: &Chain) -> [i32; 2] {
    let (first, last) = (chain.ways[0], chain.ways[chain.ways.len() - 1]);
    [network.node_at_end(first.reversed()).id, network.node_at_end(last).id]
}

pub(super) fn draw(
    network: &TrackNetwork,
    names: &Names,
    lines: &Lines,
    segments: &[i32],
    chains: &[Chain],
    platforms: &[i32],
) -> Diagram {
    if chains.is_empty() {
        return Diagram::default();
    }
    let ends: Vec<[i32; 2]> = chains.iter().map(|chain| ends_of(network, chain)).collect();
    let lanes = lanes_of(names, lines, segments, chains);
    let heights = heights_of(lines, chains, &ends, &lanes);
    let places = places_of(chains, &ends, &lanes, &heights);
    let paths: Vec<Vec<Vec2>> = (0..chains.len())
        .map(|i| {
            let [from, to] = ends[i].map(|node| vec2(places[&node], heights[&node] * LANE));
            path_between(from, to, lanes[i].map(|lane| lane as f32 * LANE))
        })
        .collect();

    let mut drawing = Diagram::default();
    let mut found: HashMap<i32, (usize, f32, f32)> = HashMap::new();
    for (i, (chain, path)) in chains.iter().zip(&paths).enumerate() {
        let length = chain.to - chain.from;
        let mut before = 0.0;
        for way in &chain.ways {
            let after = before + network.length_of(*way);
            let points = part_of(path, before / length, after / length);
            for (arrival, at, is_onward) in [(*way, after, true), (way.reversed(), before, false)] {
                if let Some(signal) = network.signal_at_end(arrival).filter(|signal| !signal.kind.is_speed_board()) {
                    let signal = DrawnSignal { id: signal.id, at: point_on(path, at / length), is_onward };
                    if drawing.signals.iter().all(|known| known.id != signal.id) {
                        drawing.signals.push(signal);
                    }
                }
            }
            found.insert(way.segment_id, (i, before, after));
            drawing.pieces.push(Piece { segment_id: way.segment_id, points });
            before = after;
        }
        name_tracks(network, names, chain, path, &mut drawing.names);
    }
    for id in platforms {
        let platform = &network.platforms()[id];
        let mut span: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        let steps = ceil_to_int(platform.length() / 20.0).max(20);
        for step in 0..=steps {
            let (curve, at) = platform.curve_at(platform.length() * step as f32 / steps as f32);
            let Some(track) = network.find(curve.point_at(at), 3.0) else { continue };
            let Some((chain, before, after)) = found.get(&track.segment_id) else { continue };
            let is_forward = lines.courses[&track.segment_id].onward.forward;
            let along = if is_forward { before + track.distance } else { after - track.distance };
            let part = span.entry(*chain).or_insert((along, along));
            *part = (part.0.min(along), part.1.max(along));
        }
        let Some((chain, (from, to))) = span.into_iter().max_by(|a, b| (a.1.1 - a.1.0).total_cmp(&(b.1.1 - b.1.0)))
        else {
            continue;
        };
        let (curve, at) = platform.curve_at(platform.length() / 2.0);
        let Some(track) = network.find(curve.point_at(at), 3.0) else { continue };
        let is_forward = lines.courses[&track.segment_id].onward.forward;
        let heading = network.heading_at(track) + if is_forward { 0.0 } else { PI };
        let away = platform.point_at(platform.length() / 2.0, 1.0) - curve.point_at(at);
        let length = chains[chain].to - chains[chain].from;
        drawing.platforms.push(DrawnPlatform {
            id: *id,
            from: point_on(&paths[chain], from / length),
            to: point_on(&paths[chain], to / length),
            side: away.dot(right_of(heading)).signum(),
        });
    }
    move_into_view(&mut drawing);
    drawing
}

/// Tracks get a line each: 0 for the main one, those to its left are less.
fn lanes_of(names: &Names, lines: &Lines, segments: &[i32], chains: &[Chain]) -> Vec<Option<i32>> {
    let numbered = Lines::tracks_among(chains);
    let is_named = |chain: &Chain| chain.ways.iter().any(|way| names.track(way.segment_id).is_some());
    let mut tracks: Vec<usize> = (0..chains.len())
        .filter(|i| is_named(&chains[*i]) || numbered.iter().any(|track| std::ptr::eq(*track, &chains[*i])))
        .collect();
    let longest = (0..chains.len()).max_by(|a, b| {
        let length = |i: &usize| chains[*i].to - chains[*i].from;
        length(a).total_cmp(&length(b))
    });
    if tracks.is_empty() {
        tracks.extend(longest);
    }
    let candidates: Vec<&Chain> = tracks.iter().map(|i| &chains[*i]).collect();
    let main = lines.main_track(segments, &candidates);
    let aside: Vec<f32> = chains.iter().map(|chain| lines.beside(main, chain)).collect();
    tracks.sort_by(|a, b| {
        let is_main = |i: &usize| !std::ptr::eq(&chains[*i], main);
        is_main(a).cmp(&is_main(b)).then(aside[*a].abs().total_cmp(&aside[*b].abs()))
    });

    let mut lanes: Vec<Option<i32>> = vec![None; chains.len()];
    for (position, i) in tracks.iter().copied().enumerate() {
        let placed = &tracks[..position];
        let meets = |j: usize| chains[i].from < chains[j].to - 1.0 && chains[j].from < chains[i].to - 1.0;
        let is_free = |lane: i32| placed.iter().all(|j| lanes[*j] != Some(lane) || !meets(*j));
        let side = if aside[i] < 0.0 { -1 } else { 1 };
        let is_beyond = |lane: i32| lane * side >= 0;
        let nearest = placed.iter().filter(|j| meets(**j)).filter_map(|j| lanes[*j]).filter(|lane| is_beyond(*lane));
        let least = nearest.map(|lane| lane * side + 1).max().unwrap_or(0);
        let in_line = placed.iter().filter(|j| (aside[**j] - aside[i]).abs() < IN_LINE).filter_map(|j| lanes[*j]);
        let in_line = in_line.filter(|lane| lane * side >= least && is_free(*lane)).min_by_key(|lane| lane.abs());
        // What lies far aside does not go on in the line of the main track.
        let least = if least == 0 && aside[i].abs() >= IN_LINE && position > 0 { 1 } else { least };
        lanes[i] = in_line.or_else(|| (least..).map(|lane| lane * side).find(|lane| is_free(*lane)));
    }
    lanes
}

/// How many lines below the main track every joint between chains is drawn.
fn heights_of(lines: &Lines, chains: &[Chain], ends: &[[i32; 2]], lanes: &[Option<i32>]) -> HashMap<i32, f32> {
    let chain_of: HashMap<i32, usize> = chains
        .iter()
        .enumerate()
        .flat_map(|(i, chain)| chain.ways.iter().map(move |way| (way.segment_id, i)))
        .collect();
    let mut tracks: Vec<usize> = (0..chains.len()).filter(|i| lanes[*i].is_some()).collect();
    tracks.sort_by_key(|i| lanes[*i].map(i32::abs));
    let mut heights: HashMap<i32, f32> = HashMap::new();
    // Every track goes straight on through switches, up to where one nearer to the main track is.
    for track in tracks {
        let lane = lanes[track].unwrap_or(0) as f32;
        let ways = &chains[track].ways;
        for (first, mut end) in [(ways[ways.len() - 1], 1), (ways[0].reversed(), 0)] {
            let (mut at, mut way): (usize, TrackTravel) = (track, first);
            let mut seen = HashSet::from([track]);
            while !heights.contains_key(&ends[at][end]) {
                heights.insert(ends[at][end], lane);
                let Some(next) = lines.straight_on(way) else { break };
                let Some(chain) = chain_of.get(&next.segment_id).filter(|chain| seen.insert(**chain)) else { break };
                if lanes[*chain].is_some_and(|other| other as f32 != lane) {
                    break;
                }
                at = *chain;
                let ways = &chains[at].ways;
                let is_onward = ways.contains(&next);
                (way, end) = if is_onward { (ways[ways.len() - 1], 1) } else { (ways[0].reversed(), 0) };
            }
        }
    }
    // The others lie between their neighbours.
    let mut open: Vec<i32> = ends.iter().flatten().copied().filter(|node| !heights.contains_key(node)).collect();
    open.sort_unstable();
    open.dedup();
    open.iter().for_each(|node| {
        heights.insert(*node, 0.0);
    });
    for _ in 0..60 {
        for node in &open {
            let beside = ends.iter().filter_map(|[a, b]| match (a == node, b == node) {
                (true, false) => Some(b),
                (false, true) => Some(a),
                _ => None,
            });
            let beside: Vec<f32> = beside.map(|other| heights[other]).collect();
            if !beside.is_empty() {
                heights.insert(*node, beside.iter().sum::<f32>() / beside.len() as f32);
            }
        }
    }
    heights
}

/// How far to the right every joint is drawn.
fn places_of(
    chains: &[Chain],
    ends: &[[i32; 2]],
    lanes: &[Option<i32>],
    heights: &HashMap<i32, f32>,
) -> HashMap<i32, f32> {
    // Where they are along the line.
    let mut along: HashMap<i32, f32> = HashMap::new();
    for (chain, [from, to]) in chains.iter().zip(ends) {
        along.entry(*from).or_insert(chain.from);
        along.entry(*to).or_insert(chain.to);
    }
    let width = |i: usize| {
        let [from, to] = ends[i].map(|node| heights[&node]);
        let (scale, least, most) = if lanes[i].is_some() { TRACK_WIDTH } else { PIECE_WIDTH };
        let slants = match lanes[i] {
            Some(lane) => (from - lane as f32).abs() + (to - lane as f32).abs(),
            None => (to - from).abs(),
        };
        let level = ((chains[i].to - chains[i].from) * scale).clamp(least, most);
        let slants = slants * LANE * SLANT;
        if lanes[i].is_some() { level + slants } else { level.max(slants) }
    };
    let mut nodes: Vec<i32> = along.keys().copied().collect();
    nodes.sort_by(|a, b| along[a].total_cmp(&along[b]).then(a.cmp(b)));
    let mut places: HashMap<i32, f32> = HashMap::new();
    let (mut last, mut before) = (0.0, along[&nodes[0]]);
    for node in nodes {
        // They stay in their order, so that what lies beside each other does so in the drawing.
        let next = last + ((along[&node] - before) * SQUEEZED).min(MOST_SQUEEZED);
        let arriving = (0..chains.len()).filter(|i| ends[*i][1] == node);
        let arriving = arriving.filter_map(|i| Some(places.get(&ends[i][0])? + width(i)));
        let place = arriving.fold(next, f32::max);
        places.insert(node, place);
        (last, before) = (place, along[&node]);
    }
    places
}

/// Tracks are level, with slants at both ends. Other pieces slant next to the end that is nearer to the main track.
fn path_between(from: Vec2, to: Vec2, level: Option<f32>) -> Vec<Vec2> {
    let room = to.x - from.x;
    let slant = |height: f32| height.abs() * SLANT;
    let mut path = match level {
        Some(level) => {
            let (first, last) = (slant(level - from.y), slant(to.y - level));
            let scale = if first + last > room.abs() { room.abs() / (first + last) } else { 1.0 };
            let (first, last) = (first * scale * room.signum(), last * scale * room.signum());
            vec![from, vec2(from.x + first, level), vec2(to.x - last, level), to]
        }
        None => {
            let width = slant(to.y - from.y).min(room.abs()) * room.signum();
            let bend = if from.y.abs() < to.y.abs() { vec2(from.x + width, to.y) } else { vec2(to.x - width, from.y) };
            vec![from, bend, to]
        }
    };
    path.dedup_by(|a, b| a.distance(*b) < 0.01);
    if path.len() < 2 {
        path.push(to);
    }
    path
}

fn length_of(path: &[Vec2]) -> f32 {
    path.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// At a share of its length.
fn point_on(path: &[Vec2], share: f32) -> Vec2 {
    let mut left = length_of(path) * share.clamp(0.0, 1.0);
    for pair in path.windows(2) {
        let length = pair[0].distance(pair[1]);
        if left <= length && length > 0.0 {
            return pair[0].lerp(pair[1], left / length);
        }
        left -= length;
    }
    path[path.len() - 1]
}

fn part_of(path: &[Vec2], from: f32, to: f32) -> Vec<Vec2> {
    let whole = length_of(path).max(0.001);
    let mut points = vec![point_on(path, from)];
    let mut before = 0.0;
    for pair in path.windows(2) {
        before += pair[0].distance(pair[1]);
        if before > from * whole + 0.01 && before < to * whole - 0.01 {
            points.push(pair[1]);
        }
    }
    points.push(point_on(path, to));
    points
}

/// Writes the number of every track on this chain in the middle of its longest level part.
fn name_tracks(network: &TrackNetwork, names: &Names, chain: &Chain, path: &[Vec2], drawn: &mut Vec<DrawnName>) {
    let length = chain.to - chain.from;
    let mut parts: Vec<(&str, f32, f32)> = Vec::new();
    let mut before = 0.0;
    for way in &chain.ways {
        let after = before + network.length_of(*way);
        if let Some(name) = names.track(way.segment_id) {
            match parts.last_mut().filter(|(last, ..)| *last == name) {
                Some(part) => part.2 = after,
                None => parts.push((name, before, after)),
            }
        }
        before = after;
    }
    for (name, from, to) in parts {
        let points = part_of(path, from / length, to / length);
        let level = points.windows(2).filter(|pair| (pair[0].y - pair[1].y).abs() < 0.5);
        let level = level.max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])));
        let (at, width) = level.map_or_else(
            || (point_on(path, (from + to) / 2.0 / length), 0.0),
            |pair| ((pair[0] + pair[1]) / 2.0, pair[0].distance(pair[1])),
        );
        drawn.push(DrawnName { name: name.to_owned(), at, width });
    }
}

fn move_into_view(drawing: &mut Diagram) {
    let points = || drawing.pieces.iter().flat_map(|piece| piece.points.iter().copied());
    let low = points().fold(Vec2::INFINITY, Vec2::min);
    let high = points().fold(Vec2::NEG_INFINITY, Vec2::max);
    let by = vec2(MARGIN, MARGIN) - low;
    drawing.size = high - low + 2.0 * vec2(MARGIN, MARGIN);
    drawing.pieces.iter_mut().flat_map(|piece| &mut piece.points).for_each(|point| *point += by);
    drawing.signals.iter_mut().for_each(|signal| signal.at += by);
    drawing.names.iter_mut().for_each(|name| name.at += by);
    for platform in &mut drawing.platforms {
        platform.from += by;
        platform.to += by;
    }
}
