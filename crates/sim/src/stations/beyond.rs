//! Where lines of real places leave the map: through a tunnel at its edge, to a station that nobody sees. It has two tracks:
//! trains appear on one and leave from there, and come to the other one and are gone. As it is a station like any other, trains
//! wait in it for those that come towards them.

use super::StationLayout;
use crate::map::{Map, Tunnel};
use crate::math::{Vec2, direction, min_by_key, right_of};
use crate::signals::{NamedPlace, SignalType};
use crate::tracks::{TrackCurve, TrackEquipment, TrackNetwork, TrackTravel};
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

/// A line, of one track or two, that goes on beyond the map.
#[derive(Clone, Debug)]
pub struct LineEnd<'a> {
    /// The station it leads to.
    pub name: &'a str,
    /// Where its tracks end.
    pub ends: &'a [Vec2],
    /// Metres to the right that the station lies from the line. For one beside another line.
    pub aside: f32,
    /// Metres from the edge of the map to where its tracks leave their straight way. For one whose tracks run on both sides
    /// of another line, past the end of that.
    pub after: f32,
}

/// Metres from a point given for the end of a track to that.
const NEAR: f32 = 5.0;
/// Metres from the edge of the map to the station. Trains gain speed there before anybody sees them.
const LEAD: f32 = 500.0;
/// Metres that such a line takes beyond the edge. What is to go round it goes on straight for so long.
pub const LENGTH_BEYOND: f32 = 1600.0;
/// The length of the tracks in it, which is the longest a train can be and some more.
const TRACK: f32 = 720.0;
const APART: f32 = Tunnel::TRACK_SPACING;
/// In metres. As wide as this trains hardly have to slow down.
const RADIUS: f32 = 1500.0;
/// The same where the track only has to get straight.
const LEAST_RADIUS: f32 = 400.0;
/// How far aslant the back of a hill can be.
const MOST_SLANT: f32 = 1.5;
/// Metres between a signal and a switch.
const CLEAR: f32 = 20.0;

/// Whether a station lies off the map.
pub fn is_beyond(network: &TrackNetwork, entries: &[i32]) -> bool {
    let is_out = |id: &i32| {
        let signal = &network.signals()[id];
        !network.map().has(network.nodes()[&signal.node_id].position, 0.0)
    };
    entries.first().is_some_and(is_out)
}

/// The segments of the tracks that trains come to in a station beyond the map, or else of those they appear on. Trains keep
/// right.
pub fn tracks_beyond(network: &TrackNetwork, station: &StationLayout, appear: bool) -> Vec<Vec<i32>> {
    let place = |id: &i32| network.nodes()[&network.signals()[id].node_id].position;
    let Some(entry) = station.entries.first().map(place) else { return Vec::new() };
    // Not the piece up to where two tracks are joined.
    let tracks: Vec<_> = station.tracks.iter().filter(|track| track.length > TRACK / 2.0).collect();
    let middle = tracks.iter().map(|track| track.place).sum::<Vec2>() / tracks.len().max(1) as f32;
    let right = right_of((middle - entry).to_angle());
    let is_right = |at: Vec2| (at - middle).dot(right) > 0.0;
    tracks.into_iter().filter(|track| is_right(track.place) != appear).map(|track| track.segments.clone()).collect()
}

/// Goes on along a straight line and moves aside on the way, in two bends.
fn aside(from: Vec2, heading: f32, right: f32) -> Vec<TrackCurve> {
    if right.abs() < 0.001 {
        return Vec::new();
    }
    let turn = (1.0 - right.abs() / 2.0 / RADIUS).acos();
    let first = TrackCurve::new(from, heading, RADIUS * turn, right.signum() / RADIUS);
    vec![first, TrackCurve::new(first.end(), first.end_heading(), RADIUS * turn, -right.signum() / RADIUS)]
}

/// Metres along the line that this takes.
fn length_aside(right: f32) -> f32 {
    2.0 * RADIUS * (1.0 - right.abs() / 2.0 / RADIUS).acos().sin()
}

/// Lets a line go on into a tunnel, and to a station beyond the map. What a player does later cannot undo it.
pub fn lay_beyond(network: &mut TrackNetwork, line: &LineEnd) -> Result<(), String> {
    let known: HashSet<i32> = network.segments().keys().copied().collect();
    let mut ends = Vec::new();
    for at in line.ends {
        let near = network.dead_ends().into_iter().filter(|end| end.node.position.distance(*at) < NEAR);
        let end = min_by_key(near, |end| end.node.position.distance(*at));
        ends.push(end.ok_or_else(|| format!("{}: no track ends at {at}", line.name))?);
    }
    let Some(first) = ends.first() else { return Err(format!("{}: it has no track", line.name)) };
    // As the first track leads. The other one hardly differs.
    let out = first.heading;
    let (along, across) = (direction(out), right_of(out));
    let equipment = first.segment.equipment;
    let edge = to_edge(network.map(), first.node.position, along);
    let middle = ends.iter().map(|end| end.node.position.dot(across)).sum::<f32>() / ends.len() as f32;
    // Metres beyond the edge, and to the right of the line's middle.
    let at = |beyond: f32, right: f32| edge + along * beyond + across * (middle + right - edge.dot(across));
    ends.sort_by(|a, b| a.node.position.dot(across).total_cmp(&b.node.position.dot(across)));

    let count = ends.len() as f32;
    let right_at = |i: usize| (i as f32 - (count - 1.0) / 2.0) * APART + line.aside;
    let moves = ends.iter().enumerate().map(|(i, end)| (right_at(i) + middle - end.node.position.dot(across)).abs());
    // Their ends may still lead a little aside until the edge.
    let begin = LEAD.max(line.after + length_aside(moves.fold(0.0, f32::max) + APART));
    for (i, end) in ends.iter().enumerate() {
        let mut curves: Vec<TrackCurve> = Vec::new();
        let turn = (out - end.heading + PI).rem_euclid(TAU) - PI;
        if turn.abs() > 1e-4 {
            curves.push(TrackCurve::new(
                end.node.position,
                end.heading,
                LEAST_RADIUS * turn.abs(),
                turn.signum() / LEAST_RADIUS,
            ));
        }
        let from = curves.last().map_or(end.node.position, TrackCurve::end);
        let bend_at = at(line.after, 0.0).dot(along) - from.dot(along);
        if bend_at < 1.0 {
            return Err(format!("{}: its track ends too far out", line.name));
        }
        curves.push(TrackCurve::new(from, out, bend_at, 0.0));
        let bend = from + along * bend_at;
        curves.extend(aside(bend, out, right_at(i) + middle - bend.dot(across)));
        let straight = curves[curves.len() - 1].end();
        let far = at(begin + yard_length(), 0.0).dot(along);
        curves.push(TrackCurve::new(straight, out, far - straight.dot(along), 0.0));
        let [from, to] = [end.node.position, curves[curves.len() - 1].end()].map(|at| network.anchor_at(at, 0.01));
        network.build(from, to, curves, equipment);
    }

    let mut put = |beyond: f32, right: f32, heading: f32, kind: SignalType| {
        let anchor = network.anchor_at(at(beyond, right + line.aside), 0.5);
        network.place_signal(&anchor, heading, kind, 0, false);
    };
    let rights: Vec<f32> = (0..ends.len()).map(|i| (i as f32 - (count - 1.0) / 2.0) * APART).collect();
    for right in &rights {
        put(begin, *right, out, SignalType::Entry);
    }
    let exits = begin + CLEAR + length_aside(APART) + CLEAR;
    let far = begin + yard_length();
    if rights.len() == 1 {
        // Trains appear on the left track, seen from the map.
        let from = at(begin + CLEAR, line.aside);
        lay_aside(network, from, out, -APART, Some(at(far, line.aside - APART)), equipment);
    } else {
        // Only so that both tracks belong to one station.
        let from = at(begin + CLEAR, rights[0] + line.aside);
        lay_aside(network, from, out, APART, None, equipment);
    }
    let sides = if rights.len() == 1 { vec![-APART, 0.0] } else { rights };
    for right in sides {
        let anchor = network.anchor_at(at(exits, right + line.aside), 0.5);
        network.place_signal(&anchor, out + PI, SignalType::Exit, 0, false);
    }

    let mut names = network.station_names().to_vec();
    names.push(NamedPlace {
        name: line.name.to_owned(),
        place: at(exits + CLEAR, line.aside + sides_middle(ends.len())),
    });
    network.set_station_names(names);
    let new: Vec<i32> = network.segments().keys().copied().filter(|id| !known.contains(id)).collect();
    network.fix(&new);
    network.forget_steps();
    Ok(())
}

/// To the right of the line, where there surely is a track.
fn sides_middle(tracks: usize) -> f32 {
    if tracks == 1 { 0.0 } else { APART / 2.0 }
}

/// From the entry signal to where the track ends.
fn yard_length() -> f32 {
    CLEAR + length_aside(APART) + CLEAR + TRACK
}

/// Track from a switch to the side, and on up to a place if that is given, or else to a switch in the track there.
fn lay_aside(
    network: &mut TrackNetwork,
    from: Vec2,
    heading: f32,
    right: f32,
    far: Option<Vec2>,
    equipment: TrackEquipment,
) {
    let mut curves = aside(from, heading, right);
    let end = curves[curves.len() - 1].end();
    curves.extend(far.map(|far| TrackCurve::new(end, heading, (far - end).dot(direction(heading)), 0.0)));
    let [from, to] = [from, curves[curves.len() - 1].end()].map(|at| network.anchor_at(at, 0.5));
    network.build(from, to, curves, equipment);
}

/// The place on the map's edge that a straight line leads to.
fn to_edge(map: &Map, from: Vec2, along: Vec2) -> Vec2 {
    let half = map.half_size();
    let steps = [(from.x, along.x), (from.y, along.y)]
        .map(|(at, step)| if step.abs() < 1e-6 { f32::INFINITY } else { (half * step.signum() - at) / step });
    from + along * steps[0].min(steps[1])
}

/// Puts up a tunnel at the map's edge that all these tracks go through, as the first one of them leads.
pub fn add_tunnel(network: &mut TrackNetwork, tracks: &[Vec2]) -> Result<(), String> {
    let near = |at: Vec2, range| network.find(at, range).ok_or_else(|| format!("there is no track at {at}"));
    let first = near(*tracks.first().ok_or("a tunnel for no track")?, NEAR)?;
    let mut heading = network.heading_at(first);
    let place = network.point_at(first);
    // Out of the map.
    if direction(heading).dot(place) < 0.0 {
        heading += PI;
    }
    let (along, across) = (direction(heading), right_of(heading));
    let out = to_edge(network.map(), place, along);
    // Straight out over the edge that it leads to.
    let is_sideways = out.x.abs() > out.y.abs();
    let over = if is_sideways { Vec2::X * out.x.signum() } else { Vec2::Y * out.y.signum() };
    let to_back = |from: Vec2| (out - from).dot(over) / along.dot(over);
    // To the right as seen from the hill, where this is the left.
    let slant = (across.dot(over) / along.dot(over)).clamp(-MOST_SLANT, MOST_SLANT);
    let asides = tracks.iter().map(|track| (*track - place).dot(across));
    let (least, most) = asides.fold((0.0_f32, 0.0_f32), |(least, most), at| (least.min(at), most.max(at)));
    // The hill has to be long enough on its shorter side, too.
    let length = Tunnel::HILL_LENGTH + slant.abs() * ((most - least) / 2.0 + Tunnel::TRACK_TO_WALL);
    let middle = place + across * (least + most) / 2.0;
    let portal = middle + along * (to_back(middle) - length);
    let mut rights = Vec::new();
    for track in tracks {
        // It may bend a little on the way there.
        let track = near(portal + across * (*track - portal).dot(across), NEAR)?;
        rights.push((network.point_at(track) - portal).dot(across));
    }
    let [least, most] = [f32::min, f32::max].map(|pick| rights.iter().copied().reduce(pick).expect("there are some"));
    let portal = portal + across * (least + most) / 2.0;
    let half_width = (most - least) / 2.0 + Tunnel::TRACK_TO_WALL;
    network.add_tunnel(Tunnel { portal, heading: heading + PI, half_width, length: to_back(portal), slant });
    network.forget_steps();
    Ok(())
}

/// Where a train appears: on these segments with its leading end before the signal towards the map.
pub fn before_exit(network: &TrackNetwork, segments: &[i32]) -> Option<TrackTravel> {
    let travels = segments.iter().flat_map(|id| [true, false].map(|forward| TrackTravel::new(*id, forward)));
    let is_exit = |t: &TrackTravel| network.signal_at_end(*t).is_some_and(|signal| signal.kind == SignalType::Exit);
    travels.into_iter().find(is_exit)
}
