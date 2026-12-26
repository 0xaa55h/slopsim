//! Keeps the models of track and catenary up to date.

use super::square_models::SquareModels;
use super::{overhead_model, track_model};
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use bevy::prelude::*;
use imbl::OrdMap;
use sim::signals::TrackSignal;
use sim::stations::{Crosswalk, Platform, StationBuilding};
use sim::tracks::overhead::{OverheadLine, OverheadPlans, SignalMount};
use sim::tracks::{TrackNetwork, TrackSegment};
use std::collections::BTreeMap;

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Overheads>().add_systems(Update, refresh.in_set(TracksSystems));
    }
}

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
}

impl Default for Models {
    fn default() -> Self {
        Self {
            tracks: SquareModels::new("Track", |segment| segment, track_model::build),
            overheads: SquareModels::new("Overhead", |line| &line.segment, overhead_model::build),
            version: None,
        }
    }
}

fn refresh(
    railway: Res<Railway>,
    mut scenery: Scenery,
    mut overheads: ResMut<Overheads>,
    mut models: Local<Models>,
    mut planned_for: Local<Option<MastBase>>,
    mut plans: Local<OverheadPlans>,
) {
    let network = railway.network();
    let version = Some(railway.network_version());
    if models.version == version {
        return;
    }
    models.version = version;
    models.tracks.show(&mut scenery, network.segments().values());

    // Masts are shared between tracks, so all are planned at once; only what differs is built.
    let base = MastBase::of(network);
    if planned_for.as_ref() == Some(&base) {
        return;
    }
    *planned_for = Some(base);
    overheads.0 = plans.plan(network);
    models.overheads.show(&mut scenery, overheads.0.values());
}

/// Everything that masts depend on.
#[derive(PartialEq)]
struct MastBase {
    segments: OrdMap<i32, TrackSegment>,
    platforms: OrdMap<i32, Platform>,
    crosswalks: OrdMap<i32, Crosswalk>,
    buildings: OrdMap<i32, StationBuilding>,
    bare_spots: Vec<Vec2>,
    hung: Vec<TrackSignal>,
}

impl MastBase {
    fn of(network: &TrackNetwork) -> Self {
        Self {
            segments: network.segments().clone(),
            platforms: network.platforms().clone(),
            crosswalks: network.crosswalks().clone(),
            buildings: network.buildings().clone(),
            bare_spots: network.bare_spots().to_vec(),
            hung: network.signals().values().filter(|signal| signal.is_hung).cloned().collect(),
        }
    }
}
