//! Everything of Slopsim that is seen, heard and clicked.

pub mod camera_rig;
mod daylight;
pub mod detail;
pub mod model;
pub mod model_builder;
pub mod paint;
pub mod railway;
mod redraw;
mod repeated;
pub mod scenery;
pub mod terrain;
mod textures;
pub mod tracks;

use bevy::prelude::*;
use bevy::window::PresentMode;
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

/// The whole game. Needs a [`railway::Railway`] to show, or starts with an empty map.
pub struct GamePlugin {
    pub present_mode: PresentMode,
}

impl Default for GamePlugin {
    fn default() -> Self {
        Self { present_mode: PresentMode::AutoVsync }
    }
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        let window = Window { title: "Slopsim".into(), present_mode: self.present_mode, ..default() };
        // Nothing changes by itself, so frames are only drawn when something happens.
        let when_needed = UpdateMode::reactive_low_power(Duration::from_secs(60));
        app.insert_resource(WinitSettings { focused_mode: when_needed, unfocused_mode: when_needed })
            .add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
            .init_resource::<railway::Railway>()
            .init_resource::<scenery::Library>()
            .add_plugins(repeated::RepeatedPlugin)
            .init_resource::<paint::Paints>()
            .add_plugins((
                redraw::RedrawPlugin,
                daylight::DaylightPlugin,
                camera_rig::CameraRigPlugin,
                terrain::TerrainPlugin,
                tracks::TracksPlugin,
            ))
            .add_systems(
                PostUpdate,
                detail::show_details.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            );
    }
}
