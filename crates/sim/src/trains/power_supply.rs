//! Tells where trains get power. An electric locomotive needs a wire with a voltage it is made for
//! above itself; the rest of its train may stand anywhere. It coasts through neutral sections with its
//! pantograph down as long as any part of it is under one. Diesel ones work everywhere.

use super::{Fleet, Train, Vehicle, VehicleType};
use crate::math::sum;
use crate::tracks::{Catenary, TrackTravel};
use std::collections::BTreeSet;

/// What the wire does for a train that wants to go along a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Supply {
    Works,
    Missing,
    StopsInNeutral,
}

/// Places of a train's leading end, in metres, where none of its locomotives has power.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Gap {
    pub from: f32,
    pub to: f32,
    /// It is only because of a neutral section, so the train may coast.
    pub is_neutral: bool,
}

/// What the locomotives that work can do together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Engines {
    pub power: f32,
    pub pull: f32,
}

#[derive(Clone, Copy)]
struct Span {
    from: f32,
    to: f32,
}

// Metres that do not matter where a wire ends.
const TOLERANCE: f32 = 0.05;

impl Fleet {
    /// Whether a train may be led over this segment: a locomotive of it works there, or it can coast.
    pub(super) fn may_use(&self, train: &Train, segment_id: i32) -> bool {
        is_usable(train, self.catenary_of(segment_id))
    }

    /// Everything that a train may be led under.
    pub(super) fn usable_wires(&self, train: &Train) -> Vec<Catenary> {
        let all = [Catenary::None, Catenary::Dc3kV, Catenary::Ac25kV, Catenary::Neutral];
        all.into_iter().filter(|catenary| is_usable(train, *catenary)).collect()
    }

    /// Whether a vehicle of a train is a locomotive that works where it is now.
    pub fn is_fed(&self, train: &Train, index: usize) -> bool {
        let vehicle = train.cars[index].vehicle;
        if vehicle.supplies.is_empty() {
            return vehicle.is_powered();
        }
        let before = train.cars[..index].iter().fold(0.0, |metres, c| metres + c.vehicle.length);
        let at = |metres: f32| self.catenary_of(self.place_at(train, before + metres).segment_id);
        vehicle.works_under(at(vehicle.length / 2.0))
            && at(0.0) != Catenary::Neutral
            && at(vehicle.length) != Catenary::Neutral
    }

    /// Power and pull of the locomotives that work where they are now.
    pub(super) fn available(&self, train: &Train) -> Engines {
        let mut engines = Engines::default();
        for (i, vehicle) in train.vehicles().enumerate() {
            if vehicle.is_powered() && self.is_fed(train, i) {
                engines.power += vehicle.power;
                engines.pull += vehicle.pull;
            }
        }
        engines
    }

    /// Whether a train has power along a path, or can coast where it has none.
    /// The path starts with the segment under the leading end, which is `front` metres along it, and
    /// ends `stop` metres along the last one. The train may change direction first.
    pub(super) fn judge(&self, train: &Train, path: &[TrackTravel], front: f32, stop: f32, reverses: bool) -> Supply {
        if train.vehicles().any(VehicleType::needs_no_wire) {
            return Supply::Works;
        }
        if train.speed == 0.0 && self.available(train).power <= 0.0 {
            return Supply::Missing;
        }
        let before = sum(path[..path.len() - 1].iter().map(|t| self.length_of(*t)));
        let last = (before + stop).max(front + 3.0 * TOLERANCE);
        let mut result = Supply::Works;
        for gap in self.gaps_on(train, path, reverses) {
            if gap.to.min(last) - gap.from.max(front) <= TOLERANCE {
                continue;
            }
            if !gap.is_neutral {
                return Supply::Missing;
            }
            if gap.to > last {
                result = Supply::StopsInNeutral;
            }
        }
        result
    }

    /// Neutral sections on and ahead of a train's way that it has to coast through, measured from its leading end.
    pub(super) fn neutral_ahead(&self, train: &Train, path: &[TrackTravel]) -> Vec<Gap> {
        let mut segments = train.segments().chain(path.iter().map(|t| t.segment_id));
        if train.vehicles().any(VehicleType::needs_no_wire)
            || !segments.any(|id| self.catenary_of(id) == Catenary::Neutral)
        {
            return Vec::new();
        }
        self.gaps_on(train, path, false)
            .into_iter()
            .filter(|g| g.is_neutral && g.to > train.front)
            .map(|g| Gap { from: g.from - train.front, to: g.to - train.front, ..g })
            .collect()
    }

    /// Everywhere on a way that a train has no power, in metres from where its path begins.
    fn gaps_on(&self, train: &Train, path: &[TrackTravel], reverses: bool) -> Vec<Gap> {
        // Track from the train's end to the last segment.
        let mut pieces = Vec::new();
        let behind: Vec<TrackTravel> = if reverses {
            train.steps[1..].iter().map(|s| s.travel).collect()
        } else {
            train.steps[..train.steps.len() - 1].iter().rev().map(|s| s.travel).collect()
        };
        let mut at = 0.0;
        for travel in behind {
            let length = self.length_of(travel);
            pieces.push((Span { from: at - length, to: at }, self.catenary_of(travel.segment_id)));
            at -= length;
        }
        at = 0.0;
        for travel in path {
            let length = self.length_of(*travel);
            pieces.push((Span { from: at, to: at + length }, self.catenary_of(travel.segment_id)));
            at += length;
        }

        // Every locomotive is somewhere else in the train. All of them must be without power at once.
        let mut dark: Option<Vec<Span>> = None;
        let mut neutral = Vec::new();
        let mut before = 0.0;
        for vehicle in train.vehicles() {
            let half = vehicle.length / 2.0;
            let middle = before + half;
            before += vehicle.length;
            if !vehicle.is_powered() {
                continue;
            }
            let behind = if train.is_reversed != reverses { train.length() - middle } else { middle };
            let moved =
                |span: &Span, reach: f32| Span { from: span.from + behind - reach, to: span.to + behind + reach };
            let under = merge(
                pieces.iter().filter(|(_, c)| *c == Catenary::Neutral).map(|(span, _)| moved(span, half)).collect(),
            );
            let useless = pieces.iter().filter(|(_, c)| *c != Catenary::Neutral && !vehicle.works_under(*c));
            let dead = merge(useless.map(|(span, _)| moved(span, 0.0)).chain(under.iter().copied()).collect());
            neutral.extend(under);
            dark = Some(match dark {
                Some(dark) => common(&dark, &dead),
                None => dead,
            });
        }
        let is_neutral = |d: &Span| neutral.iter().any(|n| n.from <= d.from + TOLERANCE && n.to >= d.to - TOLERANCE);
        let dark = dark.unwrap_or_default();
        dark.iter().map(|d| Gap { from: d.from, to: d.to, is_neutral: is_neutral(d) }).collect()
    }

    fn catenary_of(&self, segment_id: i32) -> Catenary {
        self.network().segment(segment_id).equipment.catenary
    }
}

fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut merged: Vec<Span> = Vec::new();
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.from <= last.to + TOLERANCE => last.to = last.to.max(span.to),
            _ => merged.push(span),
        }
    }
    merged
}

fn common(first: &[Span], second: &[Span]) -> Vec<Span> {
    let pairs = first.iter().flat_map(|a| second.iter().map(move |b| (a, b)));
    let mut spans: Vec<Span> = pairs
        .map(|(a, b)| Span { from: a.from.max(b.from), to: a.to.min(b.to) })
        .filter(|s| s.to - s.from > TOLERANCE)
        .collect();
    spans.sort_by(|a, b| a.from.total_cmp(&b.from));
    spans
}

/// The voltages that locomotives among these vehicles need, or none if one works without a wire or there is none.
pub(super) fn need_of(vehicles: impl IntoIterator<Item = Vehicle>) -> Option<String> {
    let engines: Vec<Vehicle> = vehicles.into_iter().filter(|v| v.is_powered()).collect();
    if engines.is_empty() || engines.iter().any(|e| e.supplies.is_empty()) {
        return None;
    }
    let supplies: BTreeSet<Catenary> = engines.iter().flat_map(|e| e.supplies.iter().copied()).collect();
    Some(supplies.into_iter().map(Catenary::voltage).collect::<Vec<_>>().join(" nebo "))
}

fn is_usable(train: &Train, catenary: Catenary) -> bool {
    catenary == Catenary::Neutral || train.vehicles().any(|v| v.works_under(catenary))
}
