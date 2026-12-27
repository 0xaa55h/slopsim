//! Keeps the models of signals up to date, and marks set routes and occupied track.

use super::signal_model::{HANGER_DEPTH, MAST_DEPTH, SignalLook, SignalModel};
use super::{electric_signs, limit_signs};
use crate::camera_rig::Sight;
use crate::lights::Flashing;
use crate::model::{Part, Seen};
use crate::paint::Paint;
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use crate::tones::linear;
use crate::tracks::overhead_model::{BEAM_BOTTOM, BEAM_DEPTH};
use crate::tracks::{Ends, Overheads, TracksSystems, place, sweep};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::window::RequestRedraw;
use glam::Affine3A;
use sim::math::{min_by_key, right_of};
use sim::signals::{
    ElectricSign, Findings, Interlocking, Lamp, LimitSign, SignalAspect, TrackSignal, electric_signs as signs_for,
    limit_signs as limits_for,
};
use sim::stations::{ground_height_at, room_at};
use sim::tracks::overhead::{POLE_OFFSET, SignalMount};
use sim::tracks::{TrackCurve, TrackNetwork};
use std::collections::BTreeMap;

/// Metres from the track's centre to a signal.
pub const SIDE_OFFSET: f32 = 2.5;
/// Metres above the ground, and to both sides of the track's middle.
const RIBBON: [Vec2; 2] = [Vec2::new(-0.4, 0.5), Vec2::new(0.4, 0.5)];
/// Pixels from the middle of a sign within which it is hit.
const SIGN_PICK: f32 = 14.0;
const LOCKED: Color = Color::srgb(1.0, 0.85, 0.2);
const OCCUPIED: Color = Color::srgb(1.0, 0.15, 0.1);

pub struct SignalsPlugin;

impl Plugin for SignalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ElectricSigns>().init_resource::<LimitSigns>().add_systems(
            Update,
            (show_signals, show_ribbons, show_electric_signs, show_limit_signs).after(TracksSystems),
        );
    }
}

/// Puts a model beside a place on the track, or up on what holds it there. `ground` is the height
/// of what it stands on.
pub fn place_for(model: &SignalModel, room: Option<f32>, on_track: Vec2, heading: f32, ground: f32) -> Affine3A {
    let size = model.size(room);
    let (forward, right, height) = match model.mount {
        // The catenary's mast takes the place of its own, behind the head.
        SignalMount::Pole => (MAST_DEPTH * size, POLE_OFFSET, 0.0),
        SignalMount::Beam => (-BEAM_DEPTH / 2.0 - HANGER_DEPTH * size, SIDE_OFFSET, BEAM_BOTTOM - model.top * size),
        SignalMount::Ground => (0.0, SIDE_OFFSET, ground),
    };
    place(&TrackCurve::new(on_track, heading, 0.0, 0.0), forward, right, height)
        * Affine3A::from_scale(Vec3::splat(size))
}

/// Where a signal stands on the ground, or would stand if it did not hang.
pub fn foot_of(network: &TrackNetwork, signal: &TrackSignal) -> Vec2 {
    network.nodes()[&signal.node_id].position + right_of(network.heading_of(signal)) * SIDE_OFFSET
}

struct Shown {
    look: SignalLook,
    place: Affine3A,
    model: Entity,
    aspect: SignalAspect,
    lights: Option<Entity>,
    /// Its name, and where that is written.
    name: String,
    lettering: Option<Entity>,
}

/// To work out all names takes longer than a frame may on a large map, so it is done beside the game.
#[derive(Default)]
enum Naming {
    #[default]
    Done,
    Due,
    /// For this version of the track.
    Asked(Version, Task<Findings>),
}

impl Naming {
    /// Whether the names are known by now.
    fn go_on(&mut self, version: Version, control: &Interlocking) -> bool {
        if let Self::Asked(asked, task) = self
            && *asked == version
        {
            let Some(findings) = block_on(poll_once(task)) else { return false };
            control.learn(findings);
        }
        // Somebody may have been in need of them already.
        let Some(survey) = control.survey() else {
            *self = Self::Done;
            return true;
        };
        *self = Self::Asked(version, AsyncComputeTaskPool::get().spawn(async move { survey.run() }));
        false
    }
}

/// The network and the routes that something was built for.
type Built = Option<(Version, Version)>;

fn show_signals(
    railway: Res<Railway>,
    overheads: Res<Overheads>,
    mut scenery: Scenery,
    mut flashing: ResMut<Flashing>,
    mut shown: Local<BTreeMap<i32, Shown>>,
    mut built: Local<Built>,
    mut naming: Local<Naming>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (control, network) = (railway.fleet.control(), railway.network());
    let now = (railway.network_version(), railway.control_version());
    let is_network_same = built.is_some_and(|built| built.0 == now.0);
    if is_network_same && !matches!(*naming, Naming::Done) {
        if naming.go_on(now.0, control) {
            show_names(control, &mut scenery, &mut shown);
        } else {
            redraw.write(RequestRedraw);
        }
    }
    // The masts of a new game are planned a little later than its signals are shown.
    if *built == Some(now) && !overheads.is_changed() {
        return;
    }
    // Trains change routes all the time, but not what signals stand on.
    if !is_network_same || overheads.is_changed() {
        show_models(network, &overheads, &mut scenery, &mut shown);
        *naming = Naming::Due;
        redraw.write(RequestRedraw);
    }
    *built = Some(now);

    for (id, shown) in shown.iter_mut() {
        let aspect = control.aspect_of(&network.signals()[id]);
        if aspect == shown.aspect {
            continue;
        }
        if let Some(lights) = shown.lights.take() {
            scenery.remove(lights);
        }
        shown.lights = shown.look.lights(&aspect).map(|lights| scenery.dress(shown.model, lights));
        shown.aspect = aspect;
    }
    let count = |which| {
        let lamps = |a: &SignalAspect| [a.upper_yellow, a.green, a.red, a.white, a.lower_yellow, a.blue];
        shown.values().flat_map(|shown| lamps(&shown.aspect)).filter(|lamp| *lamp == which).count()
    };
    *flashing = Flashing { slow: count(Lamp::Slow), fast: count(Lamp::Fast) };
}

fn show_models(network: &TrackNetwork, overheads: &Overheads, scenery: &mut Scenery, shown: &mut BTreeMap<i32, Shown>) {
    let mut before = std::mem::take(shown);
    for signal in network.signals().values() {
        let (on_track, heading) = (network.nodes()[&signal.node_id].position, network.heading_of(signal));
        if !network.map().has(on_track, 0.0) {
            continue;
        }
        // It may stand on a platform, below its roof.
        let foot = on_track + right_of(heading) * SIDE_OFFSET;
        let room = room_at(network, foot);
        let is_faced = network.signals_at(signal.node_id).iter().any(|s| s.ahead != signal.ahead && s.is_main());
        let mount = overheads.mount_of(network, signal);
        let look = SignalLook::new(signal.kind, signal.speed, mount, room, is_faced);
        let place = place_for(look.model(), room, on_track, heading, ground_height_at(network, foot));
        let now = match before.remove(&signal.id) {
            Some(same) if (same.look, same.place) == (look, place) => same,
            other => {
                if let Some(other) = other {
                    scenery.remove(other.model);
                }
                let model = scenery.add_movable("Signal", &look.model().solid, Transform::from_matrix(place.into()));
                Shown {
                    look,
                    place,
                    model,
                    aspect: SignalAspect::DARK,
                    lights: None,
                    name: String::new(),
                    lettering: None,
                }
            }
        };
        shown.insert(signal.id, now);
    }
    for gone in before.into_values() {
        scenery.remove(gone.model);
    }
}

fn show_names(control: &Interlocking, scenery: &mut Scenery, shown: &mut BTreeMap<i32, Shown>) {
    for (id, shown) in shown {
        let name = control.names().signal(*id).unwrap_or_default();
        if shown.name == name {
            continue;
        }
        if let Some(lettering) = shown.lettering.take() {
            scenery.remove(lettering);
        }
        shown.lettering = shown.look.lettering(name).map(|lettering| scenery.dress(shown.model, lettering));
        shown.name = name.to_owned();
    }
}

fn show_ribbons(
    railway: Res<Railway>,
    mut scenery: Scenery,
    mut model: Local<Option<Entity>>,
    mut shown: Local<Vec<(TrackCurve, bool)>>,
    mut built: Local<Built>,
) {
    let control = railway.fleet.control();
    let now = (railway.network_version(), railway.control_version());
    if *built == Some(now) {
        return;
    }
    *built = Some(now);
    let mark = |id: i32| match (control.occupied().contains(&id), control.is_locked(id)) {
        (true, _) => Some(true),
        (false, true) => Some(false),
        (false, false) => None,
    };
    let network = control.network();
    let segments = network.segments().values().filter(|segment| !network.is_beyond(segment));
    let marked: Vec<_> = segments.filter_map(|s| mark(s.id).map(|is_occupied| (s.curve, is_occupied))).collect();
    if *shown == marked {
        return;
    }
    if let Some(model) = model.take() {
        scenery.remove(model);
    }
    let mut parts = Vec::new();
    for (which, color) in [(true, OCCUPIED), (false, LOCKED)] {
        let curves = marked.iter().filter(|(_, is_occupied)| *is_occupied == which).map(|(curve, _)| curve);
        let mut shape = sweep(curves, Ends::Open, &[&RIBBON]);
        shape.uvs.clear();
        shape.colors = vec![linear(color); shape.vertices.len()];
        if !shape.is_empty() {
            parts.push(Part::own(Paint::Glowing, shape).seen(Seen::FromAbove).shadowless());
        }
    }
    *model = Some(scenery.add("Ribbons", parts));
    *shown = marked;
}

/// All signs that hang in the catenary now.
#[derive(Resource, Default)]
pub struct ElectricSigns(Vec<ElectricSign>);

impl ElectricSigns {
    pub fn all(&self) -> &[ElectricSign] {
        &self.0
    }

    /// The sign seen at a place on the screen, if any.
    pub fn find_under(&self, sight: &Sight, mouse: Vec2) -> Option<&ElectricSign> {
        let away = |sign: &ElectricSign| {
            let place = electric_signs::place_of(sign).translation;
            sight.pixel_of(place.into()).distance(mouse)
        };
        let reach = (electric_signs::HALF / sight.metres_per_pixel()).max(SIGN_PICK);
        min_by_key(self.0.iter().filter(|sign| away(sign) <= reach), |sign| away(sign))
    }
}

fn show_electric_signs(
    railway: Res<Railway>,
    overheads: Res<Overheads>,
    mut scenery: Scenery,
    mut model: Local<Option<Entity>>,
    mut shown: ResMut<ElectricSigns>,
    mut built: Local<Option<Version>>,
) {
    let version = railway.network_version();
    if *built == Some(version) && !overheads.is_changed() {
        return;
    }
    *built = Some(version);
    let signs = signs_for::plan(railway.fleet.control(), overheads.lines());
    if shown.0 == signs {
        return;
    }
    if let Some(model) = model.take() {
        scenery.remove(model);
    }
    *model = Some(scenery.add("ElectricSigns", electric_signs::build(&signs)));
    shown.0 = signs;
}

/// All posts that end the stations for shunting now.
#[derive(Resource, Default)]
pub struct LimitSigns(Vec<LimitSign>);

impl LimitSigns {
    pub fn all(&self) -> &[LimitSign] {
        &self.0
    }

    /// The post seen at a place on the screen, if any.
    pub fn find_under(&self, sight: &Sight, mouse: Vec2) -> Option<&LimitSign> {
        let away = |sign: &LimitSign| {
            let middle = Vec3::from(limit_signs::place_of(sign).translation) + Vec3::Y * limit_signs::HEIGHT / 2.0;
            sight.pixel_of(middle).distance(mouse)
        };
        let reach = (limit_signs::HEIGHT / 2.0 / sight.metres_per_pixel()).max(SIGN_PICK);
        min_by_key(self.0.iter().filter(|sign| away(sign) <= reach), |sign| away(sign))
    }
}

fn show_limit_signs(
    railway: Res<Railway>,
    mut scenery: Scenery,
    mut model: Local<Option<Entity>>,
    mut shown: ResMut<LimitSigns>,
    mut built: Local<Option<Version>>,
) {
    let version = railway.network_version();
    if *built == Some(version) {
        return;
    }
    *built = Some(version);
    let mut signs = limits_for::plan(railway.network());
    signs.retain(|sign| railway.map().has(sign.on_track, 0.0));
    if shown.0 == signs {
        return;
    }
    if let Some(model) = model.take() {
        scenery.remove(model);
    }
    *model = Some(scenery.add("LimitSigns", limit_signs::build(&signs)));
    shown.0 = signs;
}
