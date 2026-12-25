//! Takes away whatever is clicked: trains, signals, masts, parts of stations, trees and track.

use super::glow::Glow;
use super::options::Options;
use super::plant_tool::{PlantTool, preview_felling};
use super::scene::{Mark, PICK_METRES, Preview, Scene, TRAIN_PICK};
use super::signal_tool::find_signal;
use super::station_tool::{find_building, find_crosswalk, find_platform, mark_building, mark_crosswalk, mark_platform};
use crate::camera_rig::distance_to_line;
use crate::signals::foot_of;
use crate::tracks::overhead_model::{BEAM_BOTTOM, BEAM_TOP, POLE_HEIGHT};
use crate::tracks::to_world;
use glam::Vec2;
use sim::math::{right_of, sum};
use sim::tracks::TrackCurve;
use sim::tracks::overhead::WireSupport;
use sim::trains::Fleet;

/// Signals stand close to track, which must stay easy to pick.
pub const SIGNAL_PICK: f32 = 1.8;
const MAST_PIXELS: f32 = 7.0;

/// What a click takes away.
enum Target {
    Train(i32),
    Signal(i32),
    Mast(Mast),
    Crosswalk(i32),
    Platform(i32),
    Building(i32),
}

/// Trees and track are not among these, as they take more than a number to find.
fn find_target(fleet: &Fleet, scene: &Scene) -> Option<Target> {
    let (network, ground) = (fleet.network(), scene.ground());
    let train = fleet.find(ground, TRAIN_PICK).map(|train| Target::Train(train.id()));
    train
        .or_else(|| find_signal(network, ground, SIGNAL_PICK).map(|signal| Target::Signal(signal.id)))
        .or_else(|| find_mast(scene).map(Target::Mast))
        .or_else(|| find_crosswalk(network, ground).map(|crosswalk| Target::Crosswalk(crosswalk.id)))
        .or_else(|| find_platform(network, ground).map(|platform| Target::Platform(platform.id)))
        .or_else(|| find_building(network, ground).map(|building| Target::Building(building.id)))
}

pub fn click(fleet: &mut Fleet, scene: &Scene, options: &Options, plants: &mut PlantTool) {
    let ground = scene.ground();
    match find_target(fleet, scene) {
        Some(Target::Train(id)) => fleet.remove(id),
        Some(Target::Signal(id)) => {
            if fleet.find_stopping_problem(id).is_none() {
                fleet.edit(|network| network.remove_signal(id));
            }
        }
        Some(Target::Mast(mast)) => fleet.edit(|network| network.remove_mast(mast.feet[0])),
        Some(Target::Crosswalk(id)) => fleet.edit(|network| network.remove_crosswalk(id)),
        Some(Target::Platform(id)) => fleet.edit(|network| network.remove_platform(id)),
        Some(Target::Building(id)) => fleet.edit(|network| network.remove_building(id)),
        None => {
            // Trees do not hide track, but the ground beside it.
            if fleet.network().find(ground, PICK_METRES).is_none() && plants.begin(true, fleet, scene, options) {
                return;
            }
            let Some(picked) = fleet.network().find(ground, scene.pick_range()) else { return };
            let stretch = fleet.network().stretch_at(picked.segment_id);
            if !fleet.is_any_on(&stretch) {
                fleet.edit(|network| network.remove(&stretch));
            }
        }
    }
}

pub fn preview(fleet: &Fleet, scene: &Scene, options: &Options, preview: &mut Preview) -> String {
    let (network, ground) = (fleet.network(), scene.ground());
    match find_target(fleet, scene) {
        Some(Target::Train(id)) => {
            for stance in fleet.stances_of(fleet.train(id)) {
                preview.highlight(TrackCurve::straight(stance.rear, stance.front), Glow::Bad);
            }
            "Klepnutím odstraníš vlak".into()
        }
        Some(Target::Signal(id)) => {
            preview.marks.push(Mark::Disc(foot_of(network, &network.signals()[&id]), 0.1));
            match fleet.find_stopping_problem(id) {
                Some(problem) => format!("Teď odstranit nejde: {problem}"),
                None => "Klepnutím odstraníš návěstidlo".into(),
            }
        }
        Some(Target::Mast(mast)) => {
            preview.marks.extend(mast.feet.iter().map(|foot| Mark::Post(*foot, Glow::Bad)));
            let Some((from, to)) = mast.beam else { return "Klepnutím odstraníš sloup trakčního vedení".into() };
            preview.ribbon(vec![TrackCurve::straight(from, to)], Glow::Bad, 1.2, BEAM_TOP + 0.1);
            "Klepnutím odstraníš bránu trakčního vedení".into()
        }
        Some(Target::Crosswalk(id)) => {
            mark_crosswalk(&network.crosswalks()[&id], false, preview);
            "Klepnutím odstraníš přechod".into()
        }
        Some(Target::Platform(id)) => {
            let platform = &network.platforms()[&id];
            mark_platform(platform, false, preview);
            format!("Klepnutím odstraníš nástupiště {}", platform.number)
        }
        Some(Target::Building(id)) => {
            let building = &network.buildings()[&id];
            mark_building(building, false, preview);
            format!("Klepnutím odstraníš budovu: {}", building.kind.name())
        }
        None => {
            let felling = network.find(ground, PICK_METRES).is_none().then(|| preview_felling(scene, options, preview));
            felling.flatten().unwrap_or_else(|| preview_track(fleet, scene, preview))
        }
    }
}

fn preview_track(fleet: &Fleet, scene: &Scene, preview: &mut Preview) -> String {
    let network = fleet.network();
    let Some(picked) = network.find(scene.ground(), scene.pick_range()) else {
        return "Klepni na to, co chceš odstranit".into();
    };
    if network.segment(picked.segment_id).fixed {
        return "Kolej z tunelu odstranit nejde".into();
    }
    let stretch = network.stretch_at(picked.segment_id);
    if fleet.is_any_on(&stretch) {
        return "Na koleji je vlak".into();
    }
    for id in &stretch {
        preview.highlight(*network.curve(*id), Glow::Bad);
    }
    format!("{:.0} m", sum(stretch.iter().map(|id| network.curve(*id).length)))
}

/// A mast, or a gantry with two of them.
struct Mast {
    feet: Vec<Vec2>,
    beam: Option<(Vec2, Vec2)>,
}

impl Mast {
    fn of(owner: &TrackCurve, support: &WireSupport) -> Self {
        let across = |offset: f32| owner.point_at(support.along) + right_of(owner.heading_at(support.along)) * offset;
        Self {
            feet: support.feet.iter().map(|foot| across(*foot)).collect(),
            beam: support.has_beam().then(|| (across(support.beam_from), across(support.beam_to))),
        }
    }
}

/// The mast or gantry under the mouse. It is tall, so what counts is where it is seen, not where it stands.
fn find_mast(scene: &Scene) -> Option<Mast> {
    let mut best = None;
    let mut nearest = MAST_PIXELS;
    for line in scene.overheads.lines().values() {
        for support in &line.supports {
            let mast = Mast::of(&line.segment.curve, support);
            let posts = mast.feet.iter().map(|foot| (to_world(*foot, 0.0), to_world(*foot, POLE_HEIGHT)));
            let beam = mast.beam.map(|(from, to)| (to_world(from, BEAM_BOTTOM), to_world(to, BEAM_BOTTOM)));
            let away = |(from, to)| distance_to_line(scene.mouse, scene.sight.pixel_of(from), scene.sight.pixel_of(to));
            let away = posts.chain(beam).map(away).fold(f32::INFINITY, f32::min);
            if away < nearest {
                (best, nearest) = (Some(mast), away);
            }
        }
    }
    best
}
