//! Keeps the models of track and catenary up to date.

use super::square_models::SquareModels;
use super::{overhead_model, track_model};
use crate::railway::{Railway, Turn, Version};
use crate::scenery::Scenery;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use sim::signals::TrackSignal;
use sim::tracks::overhead::{OverheadLine, OverheadPlans, SignalMount};
use sim::tracks::{TrackNetwork, TrackSegment};
use std::collections::BTreeMap;

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Overheads>().add_systems(Update, refresh.in_set(TracksSystems));
    }
}

/// Frames after which the masts of a new game are planned.
const MASTS_AFTER: u32 = 1;

/// Afterwards it is known where masts stand.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TracksSystems;

/// The catenary of every electrified segment.
#[derive(Resource, Default)]
pub struct Overheads(BTreeMap<i32, OverheadLine>);

impl Overheads {
    pub fn lines(&self) -> &BTreeMap<i32, OverheadLine> {
        &self.0
    }

    /// What a signal is fixed to. One to be hung up stands on the ground where there is no catenary.
    pub fn mount_of(&self, network: &TrackNetwork, signal: &TrackSignal) -> SignalMount {
        if !signal.is_hung {
            return SignalMount::Ground;
        }
        for segment in network.segments_at(signal.node_id) {
            let Some(line) = self.0.get(&segment.id) else { continue };
            let at = if segment.start_node == signal.node_id { 0.0 } else { segment.curve.length };
            if let Some(hang) = line.hangs.iter().find(|hang| (hang.along - at).abs() < 1.0) {
                return if hang.is_from_beam { SignalMount::Beam } else { SignalMount::Pole };
            }
        }
        SignalMount::Ground
    }
}

struct Models {
    tracks: SquareModels<TrackSegment>,
    overheads: SquareModels<OverheadLine>,
    version: Option<Version>,
    /// The track has changed since they were planned.
    has_masts_due: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            tracks: SquareModels::new("Track", |segment| segment, track_model::build),
            overheads: SquareModels::new("Overhead", |line| &line.segment, overhead_model::build),
            version: None,
            has_masts_due: false,
        }
    }
}

fn refresh(
    railway: Res<Railway>,
    mut scenery: Scenery,
    mut overheads: ResMut<Overheads>,
    mut models: Local<Models>,
    mut plans: Local<OverheadPlans>,
    mut turn: Local<Turn>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let network = railway.network();
    let version = railway.network_version();
    if models.version != Some(version) {
        if models.version.is_none_or(|(game, _)| game != version.0) {
            models.tracks.clear(&mut scenery);
            models.overheads.clear(&mut scenery);
            overheads.0.clear();
        }
        models.version = Some(version);
        models.tracks.plan(&mut scenery, network.segments().values().filter(|segment| !network.is_beyond(segment)));
        models.has_masts_due = true;
    }
    if models.has_masts_due {
        redraw.write(RequestRedraw);
        if turn.has_come(version, MASTS_AFTER) {
            models.has_masts_due = false;
            // Masts are shared between tracks, so all are planned at once; only what differs is built.
            if let Some(lines) = plans.plan_anew(network) {
                overheads.0 = lines;
                overheads.0.retain(|_, line| !network.is_beyond(&line.segment));
                models.overheads.plan(&mut scenery, overheads.0.values());
            }
        }
    }
    let has_built = [models.tracks.build_some(&mut scenery), models.overheads.build_some(&mut scenery)];
    if has_built.contains(&true) {
        redraw.write(RequestRedraw);
    }
}
