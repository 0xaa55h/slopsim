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
use sim::map::generate_tunnels;
use sim::tracks::TrackCurve;

pub struct LandscapePlugin;

impl Plugin for LandscapePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plants>()
            .add_systems(Update, (show_tunnels, plants::show_trees, plants::show_grass).chain());
    }
}

/// Their track is part of the railway.
fn show_tunnels(railway: Res<Railway>, mut scenery: Scenery, mut shown: Local<Option<(i32, [Entity; 2])>>) {
    if shown.as_ref().is_some_and(|(seed, _)| *seed == railway.seed) {
        return;
    }
    if let Some((_, models)) = shown.take() {
        for model in models {
            scenery.remove(model);
        }
    }
    let models = generate_tunnels(railway.seed).map(|tunnel| {
        let place = place(&TrackCurve::new(tunnel.portal, tunnel.heading, 0.0, 0.0), 0.0, 0.0, 0.0);
        scenery.add_movable("Tunnel", tunnel_model::model(), Transform::from_matrix(place.into()))
    });
    *shown = Some((railway.seed, models));
}
