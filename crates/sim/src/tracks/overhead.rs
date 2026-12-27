//! Works out where the masts of all catenary stand. One or two tracks have a mast beside each
//! track. Three or more side by side, and tracks with no room beside them, share a gantry.

use super::nearby::Surroundings;
use super::{Catenary, TrackAnchor, TrackCurve, TrackNetwork, TrackPosition, TrackSegment, TrackTravel};
use crate::math::{Vec2, ceil_to_int, direction, lerp, right_of, round_to_int, sum};
use crate::signals::TrackSignal;
use crate::stations::{Crosswalk, Platform, StationBuilding};
use imbl::OrdMap;
use imbl::ordmap::DiffItem;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Masts in one line across the track, seen from one place along the segment that owns them.
/// Everything is in metres to the right of that segment. With a beam it is a gantry.
#[derive(Clone, Debug, PartialEq)]
pub struct WireSupport {
    pub along: f32,
    pub feet: Vec<f32>,
    pub beam_from: f32,
    pub beam_to: f32,
    /// Which end of the owner lies here if a wire ends and is kept taut: -1 the start, 1 the end, else 0.
    pub tension: i32,
}

impl WireSupport {
    pub fn has_beam(&self) -> bool {
        self.beam_to > self.beam_from
    }
}

/// Where a segment's wire is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireHang {
    pub along: f32,
    /// Metres to the right of the track to what holds the arm.
    pub holder: f32,
    pub is_from_beam: bool,
}

/// The catenary of one segment, with the masts that this segment owns.
#[derive(Clone, Debug, PartialEq)]
pub struct OverheadLine {
    pub segment: TrackSegment,
    pub wire_from: f32,
    pub wire_to: f32,
    pub supports: Vec<WireSupport>,
    pub hangs: Vec<WireHang>,
    /// An insulator keeps voltage out of it there: it is neutral and the wire before it is not.
    pub is_cut_at_start: bool,
    pub is_cut_at_end: bool,
}

/// What a signal is fixed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SignalMount {
    Ground,
    Pole,
    Beam,
}

pub const POLE_OFFSET: f32 = 2.9;
/// The tube that hangs from a beam stands this far beside the wire.
pub const HANGER_OFFSET: f32 = 1.1;

const POLE_CLEARANCE: f32 = 2.3;
// The outer masts of a gantry stand outside a tight group, not squeezed in between its tracks.
const OUTER_CLEARANCE: f32 = 2.8;
// Tracks with more room between them do not count as side by side.
const MOST_GAP: f32 = 8.0;
// Tracks nearer than this are still parting at a switch, and count as one.
const LEAST_GAP: f32 = 3.0;
const GANTRY_TRACKS: usize = 3;
const REACH: f32 = 100.0;
const LONGEST_BEAM: f32 = 32.0;
// This near to the line across the track something is on it.
const ON_LINE: f32 = 0.02;
const SEARCH_STEP: f32 = 0.25;
const MAX_SPACING: f32 = 60.0;
// The mast at a free end stands just inside it.
const END_INSET: f32 = 0.5;
// Something this near beyond a switch, as a share of the spacing, makes an own mast needless.
const SHARED_WITHIN: f32 = 0.35;
const SHARED_END_WITHIN: f32 = 3.0;
const SHARED_SIGNAL_WITHIN: f32 = 1.0;
const PLATFORM_MARGIN: f32 = 0.4;
// A beam reaches this much further to get past a platform.
const PLATFORM_DETOUR: f32 = 8.0;
const CROSSWALK_MARGIN: f32 = 0.6;
// Masts move a little along the track when it is changed. This far from where the player took
// one away it still counts as the same mast.
const BARE_ALONG: f32 = 8.0;
const BARE_ACROSS: f32 = 1.0;

// With more changes than this at once it is as quick to begin anew.
const MOST_CHANGES: usize = 200;

/// The catenary of every electrified segment.
pub fn plan(network: &TrackNetwork) -> BTreeMap<i32, OverheadLine> {
    OverheadPlans::default().plan(network)
}

/// Plans the same catenary as [`plan`], but remembers what it found out about each place, and only
/// looks again where something near has changed.
#[derive(Default)]
pub struct OverheadPlans {
    segments: OrdMap<i32, TrackSegment>,
    platforms: OrdMap<i32, Platform>,
    buildings: OrdMap<i32, StationBuilding>,
    /// What only matters for all of it at once.
    whole: Option<Whole>,
    drafts: HashMap<Place, Drafted>,
}

#[derive(PartialEq)]
struct Whole {
    crosswalks: OrdMap<i32, Crosswalk>,
    bare_spots: Vec<Vec2>,
    hung: Vec<TrackSignal>,
}

impl Whole {
    fn of(network: &TrackNetwork) -> Self {
        Self {
            crosswalks: network.crosswalks().clone(),
            bare_spots: network.bare_spots().to_vec(),
            hung: network.signals().values().filter(|signal| signal.is_hung).copied().collect(),
        }
    }
}

impl OverheadPlans {
    /// None if everything stays as it was planned last.
    pub fn plan_anew(&mut self, network: &TrackNetwork) -> Option<BTreeMap<i32, OverheadLine>> {
        let whole = Some(Whole::of(network));
        if self.whole == whole && self.is_far_from_wires(network) {
            self.segments = network.segments().clone();
            return None;
        }
        self.whole = whole;
        Some(self.plan(network))
    }

    /// Whether all that has changed is track without a wire, and out of reach of any mast.
    fn is_far_from_wires(&self, network: &TrackNetwork) -> bool {
        const NEAR: f32 = REACH + POLE_OFFSET + OUTER_CLEARANCE;
        if self.platforms != *network.platforms() || self.buildings != *network.buildings() {
            return false;
        }
        let is_far = |segment: &TrackSegment| {
            let half = segment.curve.length / 2.0;
            let mut near = network.segments_near(segment.curve.point_at(half), half + NEAR);
            !is_wired(segment) && !near.any(is_wired)
        };
        self.segments.diff(network.segments()).take(MOST_CHANGES + 1).enumerate().all(|(i, change)| {
            i < MOST_CHANGES
                && match change {
                    DiffItem::Add(_, segment) | DiffItem::Remove(_, segment) => is_far(segment),
                    DiffItem::Update { old, new } => is_far(old.1) && is_far(new.1),
                }
        })
    }

    pub fn plan(&mut self, network: &TrackNetwork) -> BTreeMap<i32, OverheadLine> {
        self.forget_changed(network);
        let mut planner = Planner::new(network);
        planner.known = std::mem::take(&mut self.drafts);
        let lines = planner.plan_all();
        self.drafts = planner.drafts;
        (self.segments, self.platforms, self.buildings) =
            (network.segments().clone(), network.platforms().clone(), network.buildings().clone());
        lines
    }

    fn forget_changed(&mut self, network: &TrackNetwork) {
        // Everything on a platform or in a building may change, but these change rarely.
        if self.platforms != *network.platforms() || self.buildings != *network.buildings() {
            self.drafts.clear();
            return;
        }
        let mut changed = Vec::new();
        for change in self.segments.diff(network.segments()) {
            match change {
                DiffItem::Add(_, segment) | DiffItem::Remove(_, segment) => changed.push(Surroundings::of(segment)),
                DiffItem::Update { old, new } => changed.extend([old.1, new.1].map(Surroundings::of)),
            }
            if changed.len() > MOST_CHANGES {
                self.drafts.clear();
                return;
            }
        }
        self.drafts.retain(|_, drafted| {
            !changed.iter().any(|segment| segment.may_be_within(drafted.centre, REACH + OUTER_CLEARANCE))
        });
    }
}

/// All that is asked about a place: the segment, how far along it, the sides where signals need a
/// mast, and the tension.
type Place = (i32, u32, Vec<i32>, i32);

struct Drafted {
    centre: Vec2,
    draft: Option<Draft>,
}

/// What a signal hung up here for trains with this heading would be fixed to.
pub fn mount_at(network: &TrackNetwork, anchor: &TrackAnchor, heading: f32) -> SignalMount {
    let place = match (anchor.node_id, anchor.segment_id) {
        (Some(node), _) => network
            .segments_at(node)
            .iter()
            .find(|s| is_wired(s))
            .map(|s| TrackPosition::new(s.id, if s.start_node == node { 0.0 } else { s.curve.length })),
        (None, Some(id)) => Some(TrackPosition::new(id, network.curve(id).closest_distance(anchor.position))),
        _ => None,
    };
    let Some(at) = place else {
        return SignalMount::Ground;
    };
    let segment = network.segment(at.segment_id);
    if !is_wired(segment) {
        return SignalMount::Ground;
    }
    let planner = Planner::new(network);
    let mut headings: Vec<f32> = anchor.node_id.map_or(Vec::new(), |node| {
        network.signals_at(node).iter().filter(|s| s.is_hung).map(|s| network.heading_of(s)).collect()
    });
    headings.push(heading);
    match planner.draft_at(segment, at.distance, &planner.near(segment), &sides_of(segment, at.distance, &headings), 0)
    {
        Some(draft) if !planner.is_bare(&segment.curve, &draft.support) => {
            if draft.support.has_beam() {
                SignalMount::Beam
            } else {
                SignalMount::Pole
            }
        }
        _ => SignalMount::Ground,
    }
}

#[derive(Clone, Copy)]
struct Crossing<'a> {
    offset: f32,
    segment: &'a TrackSegment,
    along: f32,
}

#[derive(Clone)]
struct Draft {
    support: WireSupport,
    hangs: Vec<(i32, WireHang)>,
}

/// Something that holds a wire, with the support it belongs to and the segment that owns that.
struct Held {
    hang: WireHang,
    support: WireSupport,
    owner: i32,
}

/// Track that may be in the way of a mast, or hang on it.
#[derive(Clone, Copy)]
struct Near<'a> {
    segment: &'a TrackSegment,
    around: Surroundings,
}

struct Planner<'a> {
    network: &'a TrackNetwork,
    supports: HashMap<i32, Vec<WireSupport>>,
    hangs: HashMap<i32, Vec<Held>>,
    /// What was found out by the plan before, and by this one.
    known: HashMap<Place, Drafted>,
    drafts: HashMap<Place, Drafted>,
}

fn is_wired(segment: &TrackSegment) -> bool {
    segment.equipment.catenary != Catenary::None
}

impl<'a> Planner<'a> {
    fn new(network: &'a TrackNetwork) -> Self {
        Self { network, supports: HashMap::new(), hangs: HashMap::new(), known: HashMap::new(), drafts: HashMap::new() }
    }

    /// Whether the wire ends here, as no electrified track goes on.
    fn is_free_end(&self, segment: &TrackSegment, end: bool) -> bool {
        let onward = self.network.continuations(TrackTravel::new(segment.id, end));
        !onward.iter().any(|t| is_wired(self.network.segment(t.segment_id)))
    }

    /// Whether a neutral section ends here, at a wire with voltage.
    fn is_cut(&self, segment: &TrackSegment, end: bool) -> bool {
        segment.equipment.catenary == Catenary::Neutral
            && self.network.segments_at(segment.node_at(end)).iter().any(|s| s.equipment.catenary.is_live())
    }

    fn plan_all(&mut self) -> BTreeMap<i32, OverheadLine> {
        let wired: Vec<&TrackSegment> = self.network.segments().values().filter(|s| is_wired(s)).collect();
        for segment in &wired {
            self.supports.insert(segment.id, Vec::new());
            self.hangs.insert(segment.id, Vec::new());
        }

        // Signals need masts at exact places, free ends nearly so. The rest makes do with what there is.
        let mut signals: HashMap<i32, Vec<f32>> = HashMap::new();
        for signal in self.network.signals().values().filter(|s| s.is_hung) {
            signals.entry(signal.node_id).or_default().push(self.network.heading_of(signal));
        }
        // So does the electric sign at either end of a neutral section, on any side.
        for segment in &wired {
            for end in [false, true] {
                if self.is_cut(segment, end) {
                    signals.entry(segment.node_at(end)).or_default();
                }
            }
        }
        let mut held = HashSet::new();
        for segment in &wired {
            for end in [false, true] {
                let node = segment.node_at(end);
                let Some(headings) = signals.get(&node) else {
                    continue;
                };
                if !held.insert(node) || self.is_held(node) {
                    continue;
                }
                let at = if end { segment.curve.length } else { 0.0 };
                let tension = if self.is_free_end(segment, end) { tension_at(end) } else { 0 };
                let draft = self.draft_once(segment, at, &sides_of(segment, at, headings), tension);
                self.set(segment, draft);
            }
        }

        let free: HashMap<i32, [bool; 2]> =
            wired.iter().map(|s| (s.id, [self.is_free_end(s, false), self.is_free_end(s, true)])).collect();
        for segment in &wired {
            for end in [false, true] {
                if !free[&segment.id][end as usize] || signals.contains_key(&segment.node_at(end)) {
                    continue;
                }
                let length = segment.curve.length;
                let inset = END_INSET.min(length / 4.0);
                let at = self.beside_crosswalks(&segment.curve, if end { length - inset } else { inset });
                if let Some(index) = self.nearest_hang(segment.id, at, SHARED_END_WITHIN) {
                    self.tighten(segment.id, index, tension_at(end));
                } else {
                    let draft = self.draft_once(segment, at, &[], tension_at(end));
                    self.set(segment, draft);
                }
            }
        }
        // Gantries go first, so that no track gets a mast of its own right beside one, and those of the
        // longest tracks before all, so that the others find most of what they need already there.
        let mut lines: Vec<(f32, Vec<TrackTravel>)> = self
            .lines_of(&wired)
            .into_iter()
            .map(|line| (sum(line.iter().map(|t| self.network.length_of(*t))), line))
            .collect();
        lines.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        for is_gantry in [true, false] {
            for (_, line) in &lines {
                for (id, along) in self.places_on(line) {
                    let segment = self.network.segment(id);
                    let at = self.beside_crosswalks(&segment.curve, along);
                    if self.is_hung_near(segment, at, spacing_of(&segment.curve) * SHARED_WITHIN) {
                        continue;
                    }
                    let draft = self.draft_once(segment, at, &[], 0);
                    self.set(segment, draft.filter(|d| d.support.has_beam() || !is_gantry));
                }
            }
        }

        // Only now, so that no other mast takes the place of one the player does not want.
        let mut hangs = std::mem::take(&mut self.hangs);
        let mut supports = std::mem::take(&mut self.supports);
        for segment in &wired {
            let held = hangs.get_mut(&segment.id).expect("made for every wire");
            held.retain(|h| !self.is_bare(self.network.curve(h.owner), &h.support));
            supports.get_mut(&segment.id).expect("made for every wire").retain(|x| !self.is_bare(&segment.curve, x));
        }

        wired
            .iter()
            .map(|segment| {
                let mut hangs: Vec<WireHang> = hangs[&segment.id].iter().map(|h| h.hang).collect();
                hangs.sort_by(|a, b| a.along.total_cmp(&b.along));
                let mut supports = supports.remove(&segment.id).expect("made for every wire");
                supports.sort_by(|a, b| a.along.total_cmp(&b.along));
                let [starts_free, ends_free] = free[&segment.id];
                let line = OverheadLine {
                    segment: **segment,
                    wire_from: hangs.first().filter(|_| starts_free).map_or(0.0, |h| h.along),
                    wire_to: hangs.last().filter(|_| ends_free).map_or(segment.curve.length, |h| h.along),
                    supports,
                    hangs,
                    is_cut_at_start: self.is_cut(segment, false),
                    is_cut_at_end: self.is_cut(segment, true),
                };
                (segment.id, line)
            })
            .collect()
    }

    fn is_bare(&self, owner: &TrackCurve, support: &WireSupport) -> bool {
        if self.network.bare_spots().is_empty() {
            return false;
        }
        let middle = owner.point_at(support.along);
        let heading = owner.heading_at(support.along);
        self.network.bare_spots().iter().any(|spot| {
            let away = *spot - middle;
            let across = away.dot(right_of(heading));
            // Single masts change sides for signals and platforms, but remain the same mast.
            away.dot(direction(heading)).abs() <= BARE_ALONG
                && support.feet.iter().any(|foot| {
                    (across - foot).abs() <= BARE_ACROSS || !support.has_beam() && (across + foot).abs() <= BARE_ACROSS
                })
        })
    }

    /// Whether another track's gantry already passes over a joint, so its signals can hang there.
    fn is_held(&self, node: i32) -> bool {
        self.network.segments_at(node).iter().filter(|s| is_wired(s)).any(|segment| {
            let at = if segment.start_node == node { 0.0 } else { segment.curve.length };
            self.hangs[&segment.id]
                .iter()
                .any(|h| h.hang.is_from_beam && (h.hang.along - at).abs() < SHARED_SIGNAL_WITHIN)
        })
    }

    fn nearest_hang(&self, segment: i32, at: f32, mut within: f32) -> Option<usize> {
        let mut best = None;
        for (i, held) in self.hangs[&segment].iter().enumerate() {
            let distance = (held.hang.along - at).abs();
            if distance <= within {
                (best, within) = (Some(i), distance);
            }
        }
        best
    }

    /// Whether something holds the wire this near, also beyond the joints of a short segment.
    fn is_hung_near(&self, segment: &TrackSegment, at: f32, within: f32) -> bool {
        self.nearest_hang(segment.id, at, within).is_some()
            || self.is_hung_ahead(TrackTravel::new(segment.id, true), within - (segment.curve.length - at))
            || self.is_hung_ahead(TrackTravel::new(segment.id, false), within - at)
    }

    fn is_hung_ahead(&self, travel: TrackTravel, left: f32) -> bool {
        left > 0.0
            && self.network.continuations(travel).into_iter().any(|next| {
                let other = self.network.segment(next.segment_id);
                let length = other.curve.length;
                is_wired(other)
                    && (self.nearest_hang(other.id, next.along(length, 0.0), left).is_some()
                        || self.is_hung_ahead(next, left - length))
            })
    }

    fn set(&mut self, owner: &TrackSegment, draft: Option<Draft>) {
        let Some(Draft { support, hangs }) = draft else {
            return;
        };
        for (segment, hang) in hangs {
            let held = Held { hang, support: support.clone(), owner: owner.id };
            self.hangs.get_mut(&segment).expect("only wires are held").push(held);
        }
        self.supports.get_mut(&owner.id).expect("only wires have masts").push(support);
    }

    /// Lets an existing gantry also keep the wire taut that ends there.
    fn tighten(&mut self, segment: i32, index: usize, tension: i32) {
        let held = &self.hangs[&segment][index];
        let supports = self.supports.get_mut(&held.owner).expect("only wires have masts");
        let is_holder = |s: &&mut WireSupport| (s.along, s.beam_from) == (held.support.along, held.support.beam_from);
        let support = supports.iter_mut().find(is_holder).expect("what holds a wire is kept");
        if support.tension == 0 {
            support.tension = tension;
        }
    }

    /// Joins segments to lines as long as one wire would be: over every joint, and straight on at
    /// switches. How many pieces the track was laid in makes no difference to where its masts stand.
    fn lines_of(&self, wired: &[&TrackSegment]) -> Vec<Vec<TrackTravel>> {
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for segment in wired {
            if !seen.insert(segment.id) {
                continue;
            }
            let mut line = vec![TrackTravel::new(segment.id, false)];
            self.go_on(&mut line, &mut seen);
            line = line.into_iter().rev().map(TrackTravel::reversed).collect();
            self.go_on(&mut line, &mut seen);
            lines.push(line);
        }
        lines
    }

    fn go_on(&self, line: &mut Vec<TrackTravel>, seen: &mut HashSet<i32>) {
        while let Some(next) = self.next_on_line(line[line.len() - 1]) {
            if !seen.insert(next.segment_id) {
                break;
            }
            line.push(next);
        }
    }

    /// Only if each of the two is the way straight on from the other.
    fn next_on_line(&self, travel: TrackTravel) -> Option<TrackTravel> {
        self.straightest(travel).filter(|next| self.straightest(next.reversed()) == Some(travel.reversed()))
    }

    fn straightest(&self, travel: TrackTravel) -> Option<TrackTravel> {
        let bend = |t: TrackTravel| self.network.curve(t.segment_id).curvature * if t.forward { 1.0 } else { -1.0 };
        let turn = |t: TrackTravel| (bend(t) - bend(travel)).abs();
        self.network
            .continuations(travel)
            .into_iter()
            .filter(|t| is_wired(self.network.segment(t.segment_id)))
            .min_by(|a, b| turn(*a).total_cmp(&turn(*b)).then(a.segment_id.cmp(&b.segment_id)))
    }

    /// Where a line needs more masts: evenly between those it has, and half a gap before an end where
    /// the wire of another line carries on.
    fn places_on(&self, line: &[TrackTravel]) -> Vec<(i32, f32)> {
        // Counted in gaps, as these are shorter in curves.
        let mut starts = Vec::new();
        let mut held = Vec::new();
        let mut length = 0.0;
        for travel in line {
            let curve = self.network.curve(travel.segment_id);
            let spacing = spacing_of(curve);
            starts.push(length);
            held.extend(
                self.hangs[&travel.segment_id]
                    .iter()
                    .map(|h| length + travel.along(curve.length, h.hang.along) / spacing),
            );
            length += curve.length / spacing;
        }
        held.sort_by(f32::total_cmp);

        let mut places: Vec<f32> = Vec::new();
        if let (Some(first), Some(last)) = (held.first(), held.last()) {
            // From the last mast to an end that is not one.
            let towards = |room: f32| {
                let count = round_to_int(room + 0.5);
                (1..count.max(1)).map(move |i| room * i as f32 / (count as f32 - 0.5))
            };
            places.extend(towards(*first).map(|d| first - d));
            for pair in held.windows(2) {
                let gaps = round_to_int(pair[1] - pair[0]).max(1);
                places.extend((1..gaps).map(|k| lerp(pair[0], pair[1], k as f32 / gaps as f32)));
            }
            places.extend(towards(length - last).map(|d| last + d));
        } else {
            places.extend(super::spread(length, 1.0));
        }
        places.sort_by(f32::total_cmp);
        places
            .into_iter()
            .map(|place| {
                let index = starts.iter().rposition(|s| *s <= place).unwrap_or(0);
                let curve = self.network.curve(line[index].segment_id);
                let along = ((place - starts[index]) * spacing_of(curve)).min(curve.length);
                (line[index].segment_id, line[index].along(curve.length, along))
            })
            .collect()
    }

    /// Moves a place along the track so that no mast stands in the way of people.
    fn beside_crosswalks(&self, curve: &TrackCurve, mut at: f32) -> f32 {
        for crosswalk in self.network.crosswalks().values() {
            let point = curve.point_at(at);
            if !crosswalk.contains(point, CROSSWALK_MARGIN) {
                continue;
            }
            let passed = (point - crosswalk.from).dot(crosswalk.direction());
            let beside = (point - crosswalk.point_at(passed)).dot(direction(curve.heading_at(at)));
            let aside = (Crosswalk::HALF_WIDTH + CROSSWALK_MARGIN) * if beside >= 0.0 { 1.0 } else { -1.0 };
            let mut moved = at - beside + aside;
            if moved < 0.0 || moved > curve.length {
                moved = at - beside - aside;
            }
            at = moved.clamp(0.0, curve.length);
        }
        at
    }

    /// Everything that may matter for the masts of a segment. The segment itself comes first.
    fn near(&self, segment: &TrackSegment) -> Vec<Near<'a>> {
        let half = segment.curve.length / 2.0;
        let middle = segment.curve.point_at(half);
        let range = half + REACH + POLE_OFFSET + OUTER_CLEARANCE;
        let mut near: Vec<Near> = self
            .network
            .surroundings_near(middle, range)
            .into_iter()
            .map(|around| Near { segment: self.network.segment(around.segment_id), around })
            .collect();
        let itself = near.iter().position(|n| n.segment.id == segment.id).expect("it is near itself");
        near[..=itself].rotate_right(1);
        near
    }

    /// The same as [`Self::draft_at`], unless that is known already.
    fn draft_once(&mut self, segment: &TrackSegment, at: f32, signal_sides: &[i32], tension: i32) -> Option<Draft> {
        let place = (segment.id, at.to_bits(), signal_sides.to_vec(), tension);
        if let Some(drafted) = self.drafts.get(&place) {
            return drafted.draft.clone();
        }
        let drafted = self.known.remove(&place).unwrap_or_else(|| Drafted {
            centre: segment.curve.point_at(at),
            draft: self.draft_at(segment, at, &self.near(segment), signal_sides, tension),
        });
        let draft = drafted.draft.clone();
        self.drafts.insert(place, drafted);
        draft
    }

    /// `signal_sides` are those where a signal needs a mast beside the track, or a beam above.
    fn draft_at(
        &self,
        segment: &TrackSegment,
        at: f32,
        near: &[Near],
        signal_sides: &[i32],
        tension: i32,
    ) -> Option<Draft> {
        let centre = segment.curve.point_at(at);
        let heading = segment.curve.heading_at(at);
        let right = right_of(heading);
        let local: Vec<Near> =
            near.iter().copied().filter(|n| n.around.may_be_within(centre, REACH + OUTER_CLEARANCE)).collect();
        let is_clear = |offset: f32, clearance: f32| {
            let foot = centre + right * offset;
            !local
                .iter()
                .any(|n| n.around.may_be_within(foot, clearance) && n.segment.curve.distance_to(foot) < clearance)
        };
        // Masts stand on platforms only where they have to, and in buildings hardly ever.
        let is_off_platforms = |offset: f32| {
            let foot = centre + right * offset;
            !self.network.platforms().values().any(|p| p.locate(foot, PLATFORM_MARGIN).is_some())
                && !self.network.buildings().values().any(|b| b.contains(foot, PLATFORM_MARGIN))
        };

        let group = group_around(segment, at, centre, heading, &local);
        let wired: Vec<Crossing> = group.into_iter().filter(|c| is_wired(c.segment)).collect();
        if count_apart(&wired) < GANTRY_TRACKS && signal_sides.len() < 2 {
            let sides = match signal_sides {
                [only] => vec![*only],
                _ if is_off_platforms(-POLE_OFFSET) || !is_off_platforms(POLE_OFFSET) => vec![-1, 1],
                _ => vec![1, -1],
            };
            for side in sides {
                let offset = side as f32 * POLE_OFFSET;
                if is_clear(offset, POLE_CLEARANCE) {
                    let support = WireSupport { along: at, feet: vec![offset], beam_from: 0.0, beam_to: 0.0, tension };
                    let hang = WireHang { along: at, holder: offset, is_from_beam: false };
                    return Some(Draft { support, hangs: vec![(segment.id, hang)] });
                }
            }
        }

        let (first, last) = (wired[0].offset, wired[wired.len() - 1].offset);
        let search = |from: f32, side: f32| {
            let mut on_platform = None;
            let mut offset = from + side * POLE_OFFSET;
            while offset.abs() <= REACH {
                if is_clear(offset, OUTER_CLEARANCE) {
                    if is_off_platforms(offset) {
                        return Some(offset);
                    }
                    if (offset - *on_platform.get_or_insert(offset)).abs() > PLATFORM_DETOUR {
                        break;
                    }
                }
                offset += side * SEARCH_STEP;
            }
            on_platform
        };
        let (leftmost, rightmost) = (search(first, -1.0), search(last, 1.0));
        if leftmost.is_none() && rightmost.is_none() {
            return None;
        }
        let beam_from = leftmost.unwrap_or(first - HANGER_OFFSET);
        let beam_to = rightmost.unwrap_or(last + HANGER_OFFSET);
        let mut feet: Vec<f32> = leftmost.into_iter().collect();
        // Very long beams get masts between the tracks, where there is room.
        let spans = ceil_to_int((beam_to - beam_from) / LONGEST_BEAM);
        for i in 1..spans {
            let ideal = lerp(beam_from, beam_to, i as f32 / spans as f32);
            let mut away = 0.0;
            while away < LONGEST_BEAM / 4.0 {
                if let Some(offset) = [ideal - away, ideal + away].into_iter().find(|o| is_clear(*o, POLE_CLEARANCE)) {
                    feet.push(offset);
                    break;
                }
                away += SEARCH_STEP;
            }
        }
        feet.extend(rightmost);

        // All arms point the same way, whichever way a track was laid.
        let hangs = wired
            .iter()
            .map(|c| {
                let is_along = right_of(c.segment.curve.heading_at(c.along)).dot(right) >= 0.0;
                let holder = if is_along { -HANGER_OFFSET } else { HANGER_OFFSET };
                (c.segment.id, WireHang { along: c.along, holder, is_from_beam: true })
            })
            .collect();
        Some(Draft { support: WireSupport { along: at, feet, beam_from, beam_to, tension }, hangs })
    }
}

fn tension_at(end: bool) -> i32 {
    if end { 1 } else { -1 }
}

fn spacing_of(curve: &TrackCurve) -> f32 {
    // Closer masts in curves, as real wire runs straight between them.
    if curve.is_straight() { MAX_SPACING } else { MAX_SPACING.min((3.2 * curve.radius()).sqrt()) }
}

/// On which sides of a segment trains with these headings have their right: -1 is left, 1 right.
fn sides_of(segment: &TrackSegment, at: f32, headings: &[f32]) -> Vec<i32> {
    let ahead = direction(segment.curve.heading_at(at));
    let mut sides = Vec::new();
    for heading in headings {
        let side = if ahead.dot(direction(*heading)) >= 0.0 { 1 } else { -1 };
        if !sides.contains(&side) {
            sides.push(side);
        }
    }
    sides
}

/// The tracks side by side with this one, itself included, from left to right.
fn group_around<'a>(
    segment: &'a TrackSegment,
    at: f32,
    centre: Vec2,
    heading: f32,
    local: &[Near<'a>],
) -> Vec<Crossing<'a>> {
    let mut across = vec![Crossing { offset: 0.0, segment, along: at }];
    let ahead = direction(heading);
    for Near { segment: other, around } in local {
        // Most lie wholly before or behind.
        if other.id == segment.id || !around.may_reach_line(centre, ahead, ON_LINE * 2.0) {
            continue;
        }
        // The next segment of a track already found would be the same track again.
        if let Some(crossing) = crossing_of(other, centre, heading)
            && !across.iter().any(|c| (c.offset - crossing.offset).abs() < 0.05)
        {
            across.push(crossing);
        }
    }
    across.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    let mut first = across.iter().position(|c| c.segment.id == segment.id).expect("it is one of them");
    let mut last = first;
    while first > 0 && across[first].offset - across[first - 1].offset <= MOST_GAP {
        first -= 1;
    }
    while last + 1 < across.len() && across[last + 1].offset - across[last].offset <= MOST_GAP {
        last += 1;
    }
    across[first..=last].to_vec()
}

/// Where a track crosses the line square to a heading, if it runs much the same way.
fn crossing_of(track: &TrackSegment, centre: Vec2, heading: f32) -> Option<Crossing<'_>> {
    let (ahead, right) = (direction(heading), right_of(heading));
    let mut offset = 0.0;
    // The nearest point leads towards the crossing, quickly so as the tracks are nearly parallel.
    for _ in 0..8 {
        let along = track.curve.closest_distance(centre + right * offset);
        let away = track.curve.point_at(along) - centre;
        offset = away.dot(right);
        if offset.abs() > REACH {
            return None;
        }
        if away.dot(ahead).abs() < ON_LINE {
            let is_along = ahead.dot(direction(track.curve.heading_at(along))).abs() >= 0.8;
            return is_along.then_some(Crossing { offset, segment: track, along });
        }
    }
    None
}

fn count_apart(crossings: &[Crossing]) -> usize {
    let mut count = 0;
    let mut last = f32::NEG_INFINITY;
    for crossing in crossings {
        if crossing.offset - last < LEAST_GAP {
            continue;
        }
        last = crossing.offset;
        count += 1;
    }
    count
}
