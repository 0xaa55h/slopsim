//! Places signals, sets routes and marks track as occupied.

use super::glow::Glow;
use super::options::SignalWish;
use super::scene::{Ghost, Preview, Scene};
use crate::signals::{SIDE_OFFSET, SignalLook, foot_of, place_for};
use crate::tracks::Overheads;
use glam::Vec2;
use sim::math::{direction, min_by_key, right_of};
use sim::signals::{SPEED_ON_SIGHT, TrackSignal};
use sim::stations::{ground_height_at, room_at};
use sim::tracks::overhead::{SignalMount, mount_at};
use sim::tracks::{TrackAnchor, TrackCurve, TrackNetwork, TrackTravel, electrification};
use sim::trains::Fleet;
use std::f32::consts::PI;

const ARROW_LENGTH: f32 = 15.0;
/// Signals to be hung up go to a mast that stands already, if it is this near.
const MAST_SNAP: f32 = 12.0;
/// That far from the ends of track, or hardly any would be left beyond the signal.
const FROM_END: f32 = 3.0;

pub const IN_NEUTRAL: &str = "V neutrálním úseku nesmí stát hlavní návěstidlo, vlak by u něj zůstal bez proudu";

#[derive(Debug, Default)]
pub struct SignalTool {
    is_flipped: bool,
    /// The signal a route is being set from.
    route_start: Option<i32>,
}

impl SignalTool {
    pub fn flip(&mut self) {
        self.is_flipped = !self.is_flipped;
    }

    /// Drops a half-made route. False if there was none.
    pub fn cancel(&mut self) -> bool {
        self.route_start.take().is_some()
    }

    pub fn place(&self, fleet: &mut Fleet, scene: &Scene, wish: SignalWish) {
        let network = fleet.network();
        let anchor = signal_anchor(network, scene, wish);
        if !network.can_place_signal(&anchor) {
            return;
        }
        let heading = self.heading_at(network, &anchor, scene.ground());
        if !is_wrong_block(fleet, &anchor, heading, wish) && !is_in_neutral(network, &anchor, wish) {
            fleet.edit(|n| n.place_signal(&anchor, heading, wish.kind, wish.speed(), wish.is_hung));
        }
    }

    /// Shows what a click would do and returns the hint.
    pub fn preview_placing(&self, fleet: &Fleet, scene: &Scene, wish: SignalWish, preview: &mut Preview) -> String {
        let network = fleet.network();
        let anchor = signal_anchor(network, scene, wish);
        if !anchor.is_attached() {
            return "Ukaž na pravou stranu koleje".into();
        }
        if !network.can_place_signal(&anchor) {
            return "Na výhybku návěstidlo nejde postavit".into();
        }

        let heading = self.heading_at(network, &anchor, scene.ground());
        let mount = if wish.is_hung { mount_at(network, &anchor, heading) } else { SignalMount::Ground };
        let foot = anchor.position + right_of(heading) * SIDE_OFFSET;
        let room = room_at(network, foot);
        let look = SignalLook::new(wish.kind, wish.speed(), mount, room, false);
        let ground = ground_height_at(network, foot);
        let place = place_for(look.model(), room, anchor.position, heading, ground);
        preview.ghost = Some(Ghost::Signal(look, place));

        let is_wrong = is_wrong_block(fleet, &anchor, heading, wish);
        let is_in_neutral = is_in_neutral(network, &anchor, wish);
        // Shows which way the trains it is for are going.
        let arrow = TrackCurve::new(anchor.position, heading, ARROW_LENGTH, 0.0);
        preview.highlight(arrow, Glow::of(!is_wrong && !is_in_neutral));
        let hint = if is_in_neutral {
            IN_NEUTRAL
        } else if is_wrong {
            "Je tu výhybka před dalším hlavním návěstidlem. Postav sem vjezdové, nebo ho nejdřív dej před výhybku"
        } else if wish.is_hung && mount == SignalMount::Ground {
            "Kolej nemá trolej, návěstidlo bude stát na zemi"
        } else {
            "Klepnutím postavíš, {R} otočí směr"
        };
        hint.into()
    }

    /// The player has to ask for calling on with Shift, as it leads to taken track.
    pub fn click_route(&mut self, fleet: &mut Fleet, scene: &Scene) {
        let network = fleet.network();
        if let Some(from) = self.start_of_route(network) {
            if let Some(end) = find_end(network, scene.ground(), scene.pick_range())
                && fleet.control_mut().set_route(from, end, scene.is_shift).is_valid()
            {
                self.route_start = None;
            }
            return;
        }
        let Some(start) = find_start(network, scene).map(|signal| signal.id) else { return };
        match fleet.control().route_from(start).map(|route| route.id) {
            Some(route) if fleet.find_stopping_problem(start).is_none() => fleet.control_mut().cancel(route),
            Some(_) => {}
            None => self.route_start = Some(start),
        }
    }

    pub fn preview_route(&self, fleet: &Fleet, scene: &Scene, preview: &mut Preview) -> String {
        let (control, network) = (fleet.control(), fleet.network());
        let Some(from) = self.start_of_route(network) else {
            let Some(start) = find_start(network, scene) else {
                return "Klepni na návěstidlo, kde cesta začíná".into();
            };
            let shows = control.aspect_of(start).describe();
            return if control.route_from(start.id).is_none() {
                format!("{shows}. Klepnutím začneš cestu")
            } else if let Some(problem) = fleet.find_stopping_problem(start.id) {
                format!("{shows}. Cestu teď zrušit nejde: {problem}")
            } else {
                format!("{shows}. Klepnutím cestu zrušíš")
            };
        };
        let Some(end) = find_end(network, scene.ground(), scene.pick_range()) else {
            return "Klepni na cílové návěstidlo nebo konec koleje".into();
        };
        let plan = control.plan(from, end, scene.is_shift);
        for travel in &plan.path {
            preview.highlight(*network.curve(travel.segment_id), Glow::of(plan.is_valid()));
        }
        if let Some(problem) = &plan.problem {
            return if !scene.is_shift && control.plan(from, end, true).is_valid() {
                format!("{problem}. Se Shiftem dovolíš vjezd na přivolávací návěst")
            } else {
                problem.clone()
            };
        }
        if plan.routes.iter().any(|route| route.is_call_on) {
            return format!(
                "Klepnutím dovolíš jízdu na přivolávací návěst: podle rozhledu, nejvýš {SPEED_ON_SIGHT} km/h"
            );
        }
        match plan.routes.iter().map(|route| control.speed_of(route)).filter(|speed| *speed > 0).min() {
            Some(slowest) => format!("Klepnutím postavíš cestu, {slowest} km/h"),
            None => "Klepnutím postavíš cestu".into(),
        }
    }

    /// Undoing may have taken the signal away.
    fn start_of_route(&self, network: &TrackNetwork) -> Option<i32> {
        self.route_start.filter(|start| network.signals().contains_key(start))
    }

    /// The direction for which the mouse is on the right-hand side.
    fn heading_at(&self, network: &TrackNetwork, anchor: &TrackAnchor, ground: Vec2) -> f32 {
        let heading = anchor.node_id.map_or_else(|| anchor.headings[0], |id| network.nodes()[&id].heading);
        let is_on_right = (ground - anchor.position).dot(right_of(heading)) >= 0.0;
        if is_on_right != self.is_flipped { heading } else { heading + PI }
    }
}

/// Marks a section as occupied, or as free if it was.
pub fn occupy(fleet: &mut Fleet, scene: &Scene) {
    let Some(place) = fleet.network().find(scene.ground(), scene.pick_range()) else { return };
    let section = fleet.control().section_at(place.segment_id);
    let is_occupied = section.iter().any(|id| fleet.control().occupied().contains(id));
    fleet.control_mut().mark_occupied(&section, !is_occupied);
}

pub fn preview_occupying(fleet: &Fleet, scene: &Scene, preview: &mut Preview) -> String {
    let (control, network) = (fleet.control(), fleet.network());
    let Some(place) = network.find(scene.ground(), scene.pick_range()) else {
        return "Klepni na úsek, který chceš obsadit".into();
    };
    let section = control.section_at(place.segment_id);
    let is_occupied = section.iter().any(|id| control.occupied().contains(id));
    for id in section {
        preview.highlight(*network.curve(id), Glow::of(is_occupied));
    }
    if is_occupied { "Klepnutím úsek uvolníš" } else { "Klepnutím úsek obsadíš" }.into()
}

pub fn find_signal(network: &TrackNetwork, ground: Vec2, range: f32) -> Option<&TrackSignal> {
    nearest(network, ground, range, |_| true)
}

fn find_start<'a>(network: &'a TrackNetwork, scene: &Scene) -> Option<&'a TrackSignal> {
    nearest(network, scene.ground(), scene.pick_range(), TrackSignal::can_start_route)
}

fn nearest(
    network: &TrackNetwork,
    ground: Vec2,
    range: f32,
    counts: impl Fn(&TrackSignal) -> bool,
) -> Option<&TrackSignal> {
    let away = |signal: &TrackSignal| foot_of(network, signal).distance(ground);
    let near = network.signals().values().filter(|signal| counts(signal) && away(signal) <= range);
    min_by_key(near, |signal| away(signal))
}

/// The joint of a signal, or an open track end.
pub fn find_end(network: &TrackNetwork, ground: Vec2, range: f32) -> Option<i32> {
    let signals = network.signals().values().filter(|signal| signal.divides_track());
    let signals = signals.map(|signal| (signal.node_id, foot_of(network, signal).distance(ground)));
    let nodes = network.nodes().values().map(|node| (node.id, node.position.distance(ground)));
    let ends = nodes.filter(|(id, away)| *away <= range && network.segments_at(*id).len() == 1);
    min_by_key(signals.filter(|(_, away)| *away <= range).chain(ends), |(_, away)| *away).map(|(id, _)| id)
}

/// Whether a block signal is about to be placed before a switch, which only entry signals may guard.
fn is_wrong_block(fleet: &Fleet, anchor: &TrackAnchor, heading: f32, wish: SignalWish) -> bool {
    if wish.kind != sim::signals::SignalType::Block {
        return false;
    }
    let network = fleet.network();
    // Just beyond the signal, in its direction.
    network.find(anchor.position + direction(heading) * 0.5, 1.0).is_some_and(|place| {
        let is_forward = (network.heading_at(place) - heading).cos() > 0.0;
        fleet.control().guards_switch(vec![TrackTravel::new(place.segment_id, is_forward)])
    })
}

/// Whether a train could be made to stand where it has no power.
fn is_in_neutral(network: &TrackNetwork, anchor: &TrackAnchor, wish: SignalWish) -> bool {
    (wish.kind.is_controlled() || wish.kind.is_automatic()) && electrification::is_inside_neutral(network, anchor)
}

fn signal_anchor(network: &TrackNetwork, scene: &Scene, wish: SignalWish) -> TrackAnchor {
    let anchor = network.anchor_at(scene.ground(), scene.pick_range());
    if !wish.is_hung {
        return anchor;
    }
    near_mast(network, scene.overheads, &anchor).unwrap_or(anchor)
}

fn near_mast(network: &TrackNetwork, overheads: &Overheads, anchor: &TrackAnchor) -> Option<TrackAnchor> {
    let line = overheads.lines().get(&anchor.segment_id?)?;
    let curve = line.segment.curve;
    let along = curve.closest_distance(anchor.position);
    let places = line.hangs.iter().map(|hang| hang.along);
    let near = places.filter(|at| (at - along).abs() <= MAST_SNAP && *at > FROM_END && *at < curve.length - FROM_END);
    let nearest = min_by_key(near, |at| (at - along).abs())?;
    Some(network.anchor_at(curve.point_at(nearest), 0.1))
}
