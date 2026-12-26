//! Lays track, joins parallel tracks and changes what track is fitted with.

use super::glow::Glow;
use super::options::Options;
use super::scene::{Mark, PICK_METRES, Preview, Scene};
use glam::Vec2;
use sim::tile_grid::TileGrid;
use sim::tracks::crossover::{self, Crossover};
use sim::tracks::electrification::{self, RefitPlan};
use sim::tracks::planner::{TrackBundle, plan_bundle};
use sim::tracks::{Catenary, TrackAnchor, TrackNetwork, TrackPosition, guides};
use sim::trains::Fleet;

/// Metres to both sides of a line that track is laid beside.
const GUIDE_SHOWN: f32 = 60.0;

#[derive(Debug, Default)]
pub struct TrackTool {
    /// Where the track being laid begins, or none before the first click.
    start: Option<TrackAnchor>,
    is_beside_left: bool,
    is_crossover_flipped: bool,
}

impl TrackTool {
    pub fn has_start(&self) -> bool {
        self.start.is_some()
    }

    /// Drops the track that was begun. False if there was none.
    pub fn cancel(&mut self) -> bool {
        self.start.take().is_some()
    }

    /// Puts parallel tracks on the other side.
    pub fn change_side(&mut self) {
        self.is_beside_left = !self.is_beside_left;
    }

    pub fn flip_crossover(&mut self) {
        self.is_crossover_flipped = !self.is_crossover_flipped;
    }

    pub fn lay(&mut self, fleet: &mut Fleet, scene: &Scene, options: &Options) {
        let anchor = anchor_under(fleet.network(), scene, options);
        let Some(start) = &self.start else {
            if !anchor.is_attached() || !anchor.headings.is_empty() {
                self.start = Some(anchor);
            }
            return;
        };
        let bundle = self.plan(fleet.network(), start, &anchor, scene, options);
        if !bundle.is_valid() {
            return;
        }
        let end = fleet.edit(|network| network.build_all(&bundle.jobs, options.equipment));
        // Joining existing track finishes the chain.
        self.start = (!anchor.is_attached()).then(|| fleet.network().anchor_at_node(&end));
    }

    pub fn preview_laying(
        &self,
        network: &TrackNetwork,
        scene: &Scene,
        options: &Options,
        preview: &mut Preview,
    ) -> String {
        let anchor = anchor_under(network, scene, options);
        preview.marks.push(Mark::Disc(anchor.position, 0.7));
        if let Some(guide) = &anchor.guide {
            let reference = network.curve(guide.reference.segment_id);
            let from = (guide.reference.distance - GUIDE_SHOWN).max(0.0);
            let to = (guide.reference.distance + GUIDE_SHOWN).min(reference.length);
            let line = reference.slice(from, to).offset(guide.offset);
            preview.ribbon(line.into_iter().collect(), Glow::Guide, 0.5, 0.6);
        }
        let Some(start) = &self.start else {
            let hint = if anchor.guide.is_some() {
                "Rovnoběžně s kolejí. Klepnutím začneš"
            } else if !anchor.is_attached() {
                "Klepnutím začneš kolej"
            } else if !anchor.headings.is_empty() {
                "Klepnutím navážeš nebo odbočíš"
            } else {
                "Tady už je výhybka nebo návěstidlo"
            };
            return hint.into();
        };

        let bundle = self.plan(network, start, &anchor, scene, options);
        for curve in bundle.jobs.iter().flat_map(|job| &job.curves) {
            preview.highlight(*curve, Glow::of(bundle.is_valid()));
        }
        if let Some(problem) = bundle.problem {
            return problem;
        }
        let least = bundle.main.min_radius();
        let radius = if least.is_infinite() { "přímá".into() } else { format!("poloměr {least:.0} m") };
        let beside = if anchor.guide.is_some() { ", rovnoběžně" } else { "" };
        format!("{:.0} m, {radius}{beside}", bundle.main.length())
    }

    fn plan(
        &self,
        network: &TrackNetwork,
        start: &TrackAnchor,
        end: &TrackAnchor,
        scene: &Scene,
        options: &Options,
    ) -> TrackBundle {
        let spacing = if self.is_beside_left { -options.track_spacing } else { options.track_spacing };
        let mut bundle = plan_bundle(network, start, end, options.track_count, spacing, !scene.is_ctrl);
        if bundle.is_valid() {
            bundle.problem = electrification::find_problem(network, &bundle.jobs, options.equipment.catenary);
        }
        bundle
    }

    fn plan_crossover(&self, network: &TrackNetwork, ground: Vec2, options: &Options) -> Crossover {
        let mut plan = crossover::plan(network, ground, options.crossover_radius, self.is_crossover_flipped);
        if plan.is_valid()
            && let Some(job) = &plan.job
        {
            plan.problem = electrification::find_problem(network, std::slice::from_ref(job), plan.equipment.catenary);
        }
        plan
    }

    pub fn build_crossover(&self, fleet: &mut Fleet, scene: &Scene, options: &Options) {
        let plan = self.plan_crossover(fleet.network(), scene.ground(), options);
        if let Crossover { job: Some(job), equipment, problem: None } = plan {
            fleet.edit(|network| network.build_all(&[job], equipment));
        }
    }

    pub fn preview_crossover(
        &self,
        network: &TrackNetwork,
        scene: &Scene,
        options: &Options,
        preview: &mut Preview,
    ) -> String {
        let plan = self.plan_crossover(network, scene.ground(), options);
        for curve in plan.job.iter().flat_map(|job| &job.curves) {
            preview.highlight(*curve, Glow::of(plan.is_valid()));
        }
        let (length, speed) = (plan.length(), plan.speed());
        plan.problem.unwrap_or_else(|| format!("Spojka {length:.0} m, {speed} km/h. Klepnutím postavíš, {{R}} otočí"))
    }
}

fn anchor_under(network: &TrackNetwork, scene: &Scene, options: &Options) -> TrackAnchor {
    let ground = scene.ground();
    let anchor = if scene.is_ctrl {
        network.anchor_at(ground, PICK_METRES)
    } else {
        guides::snap(network, ground, scene.pick_range(), options.track_spacing)
    };
    if !anchor.headings.is_empty() || anchor.is_attached() || !scene.is_shift {
        return anchor;
    }
    let snapped = TileGrid::snap_to_tile(crate::tracks::to_world(ground, 0.0));
    TrackAnchor::free(Vec2::new(snapped.x, snapped.z))
}

pub fn refit(fleet: &mut Fleet, scene: &Scene, options: &Options) {
    let Some(picked) = fleet.network().find(scene.ground(), scene.pick_range()) else { return };
    let plan = plan_refit(fleet, picked, options);
    if plan.is_valid() {
        fleet.edit(|network| network.refit(&plan.parts));
    }
}

pub fn preview_refit(fleet: &Fleet, scene: &Scene, options: &Options, preview: &mut Preview) -> String {
    let network = fleet.network();
    let Some(picked) = network.find(scene.ground(), scene.pick_range()) else {
        return "Klepni na kolej, kterou chceš přestavět".into();
    };
    let plan = plan_refit(fleet, picked, options);
    for part in &plan.parts {
        preview.highlight(network.curve(part.segment_id).slice(part.from, part.to), Glow::of(plan.is_valid()));
    }
    let length = plan.length();
    if let Some(problem) = plan.problem {
        return problem;
    }
    let (now, then) = (network.segment(picked.segment_id).equipment.catenary, options.equipment.catenary);
    if then == Catenary::Neutral {
        let what = if now == then { "Neutrální úsek" } else { "Klepnutím vložíš neutrální úsek" };
        format!("{what}, {length:.0} m")
    } else if now.is_live() && then.is_live() && now != then {
        format!("{length:.0} m, celý napájený úsek přejde na {}", then.voltage())
    } else {
        format!("{length:.0} m")
    }
}

fn plan_refit(fleet: &Fleet, picked: TrackPosition, options: &Options) -> RefitPlan {
    let network = fleet.network();
    let mut plan = electrification::plan(network, picked, options.equipment);
    let is_inserted = options.equipment.catenary == Catenary::Neutral
        && network.segment(picked.segment_id).equipment.catenary != Catenary::Neutral;
    let segments: Vec<_> = plan.parts.iter().map(|part| part.segment_id).collect();
    if is_inserted && plan.is_valid() && fleet.is_any_on(&segments) {
        plan.problem = Some("Na koleji je vlak".into());
    }
    plan
}
