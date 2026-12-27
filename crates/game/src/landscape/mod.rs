//! What the map has before anything is built: tunnels at its edges, and plants.

mod ghosts;
mod plant_models;
mod plants;
mod tunnel_model;

pub use ghosts::ghosts_of;
pub use plants::Plants;

use crate::railway::Railway;
use crate::scenery::Scenery;
use crate::tracks::place;
use bevy::prelude::*;
use sim::map::Tunnel;
use sim::tracks::TrackCurve;

pub struct LandscapePlugin;

impl Plugin for LandscapePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plants>()
            .add_systems(Update, (show_tunnels, plants::show_trees, plants::build_woods, plants::show_grass).chain());
    }
}

/// Their track is part of the railway.
fn show_tunnels(railway: Res<Railway>, mut scenery: Scenery, mut shown: Local<Option<(Vec<Tunnel>, Vec<Entity>)>>) {
    if !railway.is_changed() {
        return;
    }
    let tunnels = [railway.map().tunnels(), railway.network().tunnels().to_vec()].concat();
    if shown.as_ref().is_some_and(|(before, _)| *before == tunnels) {
        return;
    }
    if let Some((_, models)) = shown.take() {
        for model in models {
            scenery.remove(model);
        }
    }
    let models = tunnels.iter().map(|tunnel| {
        let place = place(&TrackCurve::new(tunnel.portal, tunnel.heading, 0.0, 0.0), 0.0, 0.0, 0.0);
        scenery.add_movable("Tunnel", tunnel_model::model(tunnel), Transform::from_matrix(place.into()))
    });
    *shown = Some((tunnels.clone(), models.collect()));
}
