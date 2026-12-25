//! Works out where a station ends for shunting (SŽ D1, article 247).

use super::SignalType;
use crate::math::Vec2;
use crate::tracks::{TrackNetwork, TrackTravel};
use std::collections::HashSet;
use std::f32::consts::PI;

/// Označník: a white post with a blue head for shunting that comes with this heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimitSign {
    pub on_track: Vec2,
    pub heading: f32,
}

/// Shunting may go this many metres along a segment, on its way out of a station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub travel: TrackTravel,
    pub along: f32,
    /// A shunting signal at the end of the segment marks it, so it needs no sign.
    pub is_signal: bool,
}

const BEFORE_ENTRY: f32 = 50.0;
// Where a switch is nearer than that.
const BEHIND_SWITCH: f32 = 1.0;

impl LimitSign {
    pub fn describe() -> &'static str {
        "Označník: posun smí ze stanice jen sem, dál je širá trať"
    }
}

/// The signs a network needs.
pub fn plan(network: &TrackNetwork) -> Vec<LimitSign> {
    let place = |border: Border| {
        let curve = network.curve(border.travel.segment_id);
        let at = border.travel.along(curve.length, border.along);
        let heading = curve.heading_at(at) + if border.travel.forward { 0.0 } else { PI };
        LimitSign { on_track: curve.point_at(at), heading }
    };
    borders(network).filter(|border| !border.is_signal).map(place).collect()
}

/// One for each entry signal that leads into a station.
pub fn borders(network: &TrackNetwork) -> impl Iterator<Item = Border> + '_ {
    let entries = network.signals().values().filter(|signal| signal.kind == SignalType::Entry);
    entries.filter_map(|entry| find_border(network, network.departures(entry).first().copied()?))
}

/// Looks from an entry signal into the station, up to the first switch.
fn find_border(network: &TrackNetwork, first: TrackTravel) -> Option<Border> {
    let mut sign = None;
    let mut travel = first;
    let mut walked = 0.0;
    let mut seen = HashSet::new();
    while seen.insert(travel) {
        let length = network.length_of(travel);
        let out = travel.reversed();
        if sign.is_none() && walked + length >= BEFORE_ENTRY {
            sign = Some(Border { travel: out, along: length - (BEFORE_ENTRY - walked), is_signal: false });
        }
        walked += length;
        let next = match network.continuations(travel)[..] {
            [next] if network.continuations(next.reversed()).len() == 1 => next,
            // A switch, or the track's end.
            _ => {
                return sign.or(Some(Border { travel: out, along: BEHIND_SWITCH.min(length / 2.0), is_signal: false }));
            }
        };
        let outward = network.signal_at_end(next.reversed()).map(|signal| signal.kind);
        if walked >= BEFORE_ENTRY && outward == Some(SignalType::Shunting) {
            return Some(Border { travel: next.reversed(), along: network.length_of(next), is_signal: true });
        }
        if [outward, network.signal_at_end(travel).map(|signal| signal.kind)].contains(&Some(SignalType::Entry)) {
            break;
        }
        travel = next;
    }
    sign
}

/// Whether track belongs to the open line. Entry signals tell where that begins; without any
/// sign of a line, track counts as a station.
pub fn is_on_line(network: &TrackNetwork, place: TrackTravel) -> bool {
    let mut is_line = false;
    for first in [place, place.reversed()] {
        let mut seen = HashSet::new();
        let mut open = vec![first];
        while let Some(travel) = open.pop() {
            if !seen.insert(travel) {
                continue;
            }
            match network.signal_at_end(travel) {
                Some(signal) if signal.kind == SignalType::Entry || signal.is_automatic() => {
                    is_line = true;
                    continue;
                }
                Some(signal) if signal.is_main() => return false,
                _ => {}
            }
            for next in network.continuations(travel) {
                match network.signal_at_end(next.reversed()) {
                    Some(signal) if signal.kind == SignalType::Entry => return false,
                    Some(signal) if signal.is_automatic() => is_line = true,
                    _ => open.push(next),
                }
            }
        }
    }
    is_line
}
