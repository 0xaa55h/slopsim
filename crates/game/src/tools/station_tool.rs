//! Builds platforms, crosswalks and buildings: from a first click to a second, or by dragging.

use super::glow::Glow;
use super::mode::TrackMode;
use super::options::Options;
use super::scene::{Ghost, Preview, Scene};
use glam::Vec2;
use sim::math::{ceil_to_int, direction, right_of};
use sim::stations::{
    Crosswalk, CrosswalkPlan, Platform, PlatformPlan, StationBuilding, next_station_name, plan_building,
    plan_crosswalk, plan_platform,
};
use sim::tracks::{TrackCurve, TrackNetwork};
use sim::trains::Fleet;

/// Platforms are begun beside the track, not on it.
const PLATFORM_PICK: f32 = 9.0;
const CROSSWALK_PICK: f32 = 30.0;
const RIBBON: f32 = 0.62;

#[derive(Clone, Copy, Debug)]
struct Beginning {
    place: Vec2,
    outward: Vec2,
    heading: f32,
}

#[derive(Debug, Default)]
pub struct StationTool {
    start: Option<Beginning>,
    /// Of 90 degrees each.
    turns: i32,
}

impl StationTool {
    /// Whether something has its start but not its end yet.
    pub fn has_start(&self) -> bool {
        self.start.is_some()
    }

    /// Turns the next building.
    pub fn turn(&mut self) {
        self.turns = (self.turns + 1) % 4;
    }

    /// Drops what was begun. False if there was nothing.
    pub fn cancel(&mut self) -> bool {
        self.start.take().is_some()
    }

    pub fn click(&mut self, mode: TrackMode, fleet: &mut Fleet, scene: &Scene, options: &Options) {
        let (network, ground) = (fleet.network(), scene.ground());
        if mode == TrackMode::Building {
            let plan = plan_building(network, ground, options.building, self.turns);
            if plan.is_valid() {
                fleet.edit(|n| n.add_building(plan.building));
            }
            return;
        }
        let Some(start) = self.start else {
            self.start = begin_at(mode, network, ground);
            return;
        };
        if mode == TrackMode::Platform {
            if let PlatformPlan { platform: Some(platform), problem: None, .. } =
                platform_from(start, network, ground, options)
            {
                self.start = None;
                fleet.edit(|n| n.add_platform(platform));
            }
        } else {
            let plan = crosswalk_from(start, network, ground, options);
            if plan.is_valid() {
                self.start = None;
                fleet.edit(|n| n.add_crosswalk(plan.crosswalk));
            }
        }
    }

    /// Shows what a click would do and returns the hint.
    pub fn preview(
        &self,
        mode: TrackMode,
        network: &TrackNetwork,
        scene: &Scene,
        options: &Options,
        preview: &mut Preview,
    ) -> String {
        let ground = scene.ground();
        if mode == TrackMode::Building {
            return self.preview_building(network, ground, options, preview);
        }
        let is_platform = mode == TrackMode::Platform;
        let Some(start) = self.start else {
            return match begin_at(mode, network, ground) {
                Some(begun) => mark_beginning(begun, is_platform, preview),
                None if is_platform => "Ukaž vedle koleje, kde má nástupiště začínat".into(),
                None => "Ukaž vedle kolejí, kde má přechod začínat".into(),
            };
        };
        if is_platform {
            let plan = platform_from(start, network, ground, options);
            if let Some(platform) = &plan.platform {
                mark_platform(platform, plan.is_valid(), preview);
            }
            return match (plan.problem, plan.platform) {
                (Some(problem), _) => problem,
                (None, Some(platform)) => {
                    let between = if plan.is_island { ", mezi kolejemi" } else { "" };
                    format!("{:.0} m, šířka {}{between}", platform.length(), metres(platform.width))
                }
                (None, None) => String::new(),
            };
        }
        let plan = crosswalk_from(start, network, ground, options);
        mark_crosswalk(&plan.crosswalk, plan.is_valid(), preview);
        plan.problem.unwrap_or_else(|| format!("{:.0} m, kolejí: {}", plan.crosswalk.length(), plan.tracks))
    }

    fn preview_building(
        &self,
        network: &TrackNetwork,
        ground: Vec2,
        options: &Options,
        preview: &mut Preview,
    ) -> String {
        let plan = plan_building(network, ground, options.building, self.turns);
        let building = plan.building;
        let station = network.stations().get(&building.station_id);
        let kind = if station.is_some() { "Stanice" } else { "Nová stanice" };
        let name = station.map_or_else(|| next_station_name(network.stations().values()), |s| s.name.clone());
        mark_building(&building, plan.is_valid(), preview);
        let hint = plan.problem.unwrap_or_else(|| format!("{kind} {name}. Klepnutím postavíš, {{R}} otočí"));
        preview.ghost = Some(Ghost::Building(building, building.floor(network), name));
        hint
    }
}

fn mark_beginning(begun: Beginning, is_platform: bool, preview: &mut Preview) -> String {
    let Beginning { place, outward, heading } = begun;
    if is_platform {
        let edge = place + outward * 2.2 - direction(heading) * 2.0;
        preview.ribbon(vec![TrackCurve::new(edge, heading, 4.0, 0.0)], Glow::Good, 1.0, RIBBON);
        return "Klepni na začátek a konec, nebo táhni podél koleje".into();
    }
    let across = TrackCurve::new(place - outward, outward.to_angle(), 2.0, 0.0);
    preview.ribbon(vec![across], Glow::Good, 2.0 * Crosswalk::HALF_WIDTH, RIBBON);
    "Klepni na začátek a za koleje, nebo táhni".into()
}

pub fn find_building(network: &TrackNetwork, ground: Vec2) -> Option<&StationBuilding> {
    network.buildings().values().find(|building| building.contains(ground, 0.0))
}

pub fn find_platform(network: &TrackNetwork, ground: Vec2) -> Option<&Platform> {
    network.platforms().values().find(|platform| platform.has(ground))
}

pub fn find_crosswalk(network: &TrackNetwork, ground: Vec2) -> Option<&Crosswalk> {
    network.crosswalks().values().find(|crosswalk| crosswalk.contains(ground, 0.0))
}

/// Marks the ground under a building and a little around it.
pub fn mark_building(building: &StationBuilding, is_good: bool, preview: &mut Preview) {
    const AROUND: f32 = 0.8;
    let half = right_of(building.facing) * (building.size().x / 2.0 + AROUND);
    let along = TrackCurve::straight(building.place - half, building.place + half);
    preview.ribbon(vec![along], Glow::of(is_good), building.size().y + 2.0 * AROUND, 0.1);
}

pub fn mark_platform(platform: &Platform, is_good: bool, preview: &mut Preview) {
    // In short pieces where its width changes.
    const PIECE: f32 = 6.0;
    let mut before = 0.0;
    for curve in platform.path() {
        let pieces = if platform.widths().is_none() { 1 } else { ceil_to_int(curve.length / PIECE) };
        for i in 0..pieces {
            let from = curve.length * i as f32 / pieces as f32;
            let to = curve.length * (i + 1) as f32 / pieces as f32;
            let width = platform.width_at(before + (from + to) / 2.0);
            let aside = platform.side as f32 * (platform.edge() + width / 2.0);
            let middle = curve.slice(from, to).offset(aside);
            preview.ribbon(middle.into_iter().collect(), Glow::of(is_good), width, platform.top() + 0.06);
        }
        before += curve.length;
    }
}

pub fn mark_crosswalk(crosswalk: &Crosswalk, is_good: bool, preview: &mut Preview) {
    let across = TrackCurve::straight(crosswalk.from, crosswalk.to);
    preview.ribbon(vec![across], Glow::of(is_good), 2.0 * Crosswalk::HALF_WIDTH, RIBBON);
}

fn platform_from(start: Beginning, network: &TrackNetwork, ground: Vec2, options: &Options) -> PlatformPlan {
    plan_platform(network, start.place, start.outward, ground, options.platform)
}

fn crosswalk_from(start: Beginning, network: &TrackNetwork, ground: Vec2, options: &Options) -> CrosswalkPlan {
    plan_crosswalk(network, start.place, start.heading, ground, options.crosswalk)
}

fn begin_at(mode: TrackMode, network: &TrackNetwork, ground: Vec2) -> Option<Beginning> {
    let is_platform = mode == TrackMode::Platform;
    let place = network.find(ground, if is_platform { PLATFORM_PICK } else { CROSSWALK_PICK })?;
    let (heading, on_track) = (network.heading_at(place), network.point_at(place));
    let right = right_of(heading);
    let outward = if (ground - on_track).dot(right) >= 0.0 { right } else { -right };
    Some(Beginning { place: if is_platform { on_track } else { ground }, outward, heading })
}

pub fn metres(metres: f32) -> String {
    format!("{metres:.1} m").replace('.', ",")
}
