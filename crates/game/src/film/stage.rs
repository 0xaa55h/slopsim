//! What is different outside while a film runs: there is a horizon, haze, and shadows.

use super::{Film, FilmSystems, sky::Skies};
use crate::camera_rig::CameraRig;
use crate::daylight::{SKY_STRENGTH, Sun};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;

/// The sky just above the horizon, and far things in the haze.
pub const HORIZON: Color = Color::srgb(0.72, 0.80, 0.87);
/// Hides the edge of the map.
const HAZE: f32 = 0.0008;
/// How much more light the sky gives than from above.
const MORE_SKY: f32 = 0.5 / 0.45;
/// Metres up to which there are shadows, and up to which they are finer.
const SHADOWS_UP_TO: f32 = 220.0;
const FINE_UP_TO: f32 = 22.0;
/// Pixels along each side of the pictures the sun takes of what throws shadows.
const SHADOW_PIXELS: usize = 2048;

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DirectionalLightShadowMap { size: SHADOW_PIXELS })
            .add_systems(Update, set_stage.after(FilmSystems));
    }
}

fn set_stage(
    film: Res<Film>,
    skies: Res<Skies>,
    camera: Single<Entity, With<CameraRig>>,
    sun: Single<(Entity, &mut DirectionalLight), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut commands: Commands,
    mut sky: Local<Option<Entity>>,
) {
    if film.is_on() == sky.is_some() {
        return;
    }
    let (sun, mut light) = sun.into_inner();
    // Seen from this near, things look afloat without shadows.
    light.shadow_maps_enabled = film.is_on();
    if let Some(sky) = sky.take() {
        commands.entity(sky).despawn();
        commands.entity(*camera).remove::<DistanceFog>();
        ambient.brightness = SKY_STRENGTH;
        return;
    }
    *sky = Some(commands.spawn(skies.sky()).id());
    commands.entity(*camera).insert(DistanceFog {
        color: HORIZON,
        falloff: FogFalloff::Exponential { density: HAZE },
        ..default()
    });
    ambient.brightness = SKY_STRENGTH * MORE_SKY;
    // More pictures would have everything near drawn again for a difference that is hard to see.
    let cascades = CascadeShadowConfigBuilder {
        num_cascades: 2,
        maximum_distance: SHADOWS_UP_TO,
        first_cascade_far_bound: FINE_UP_TO,
        ..default()
    };
    commands.entity(sun).insert(cascades.build());
}
