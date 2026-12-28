//! Everything of Slopsim that is seen, heard and clicked.

pub mod camera_rig;
pub mod clock;
mod daylight;
pub mod detail;
pub mod film;
pub mod keys;
pub mod landscape;
pub mod lettering;
mod lights;
pub mod model;
pub mod model_builder;
mod mouse;
pub mod paint;
mod parallel;
pub mod railway;
mod redraw;
mod repeated;
pub mod saves;
pub mod scenarios;
pub mod scenery;
pub mod settings;
pub mod signals;
pub mod sound;
pub mod stations;
pub mod terrain;
mod textures;
pub mod tones;
pub mod tools;
pub mod tracks;
pub mod ui;
pub mod vehicles;

use bevy::core_pipeline::Core3d;
use bevy::ecs::schedule::SingleThreadedExecutor;
use bevy::prelude::*;
use bevy::render::renderer::RenderGraph;
use bevy::render::{ExtractSchedule, Render, RenderApp};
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
        let plugins = DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() });
        // Bevy would create the window's surface on its render thread, but macOS allows that only on the main one.
        #[cfg(target_os = "macos")]
        let plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
        // Nothing changes by itself, so frames are only drawn when something happens.
        let when_needed = UpdateMode::reactive_low_power(Duration::from_secs_f32(redraw::LONGEST_WAIT));
        app.insert_resource(WinitSettings { focused_mode: when_needed, unfocused_mode: when_needed })
            .add_plugins(plugins)
            .init_resource::<railway::Railway>()
            .init_resource::<scenery::Library>()
            .add_plugins((settings::SettingsPlugin, repeated::RepeatedPlugin, lights::LightsPlugin))
            .init_resource::<paint::Paints>()
            .add_plugins((
                redraw::RedrawPlugin,
                clock::ClockPlugin,
                daylight::DaylightPlugin,
                camera_rig::CameraRigPlugin,
                mouse::MousePlugin,
                film::FilmPlugin,
                terrain::TerrainPlugin,
                tracks::TracksPlugin,
                signals::SignalsPlugin,
                stations::StationsPlugin,
                landscape::LandscapePlugin,
                vehicles::VehiclesPlugin,
                tools::ToolsPlugin,
                ui::UiPlugin,
                sound::SoundPlugin,
            ))
            .add_systems(
                PostUpdate,
                (detail::show_details, detail::simplify)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
            );
        use_few_threads(app);
    }
}

/// Bevy hands its systems around between all cores, though most of them take a few microseconds.
/// That takes no less time, but a third more work, whose heat slows the graphics card down.
/// Drawing still has a thread of its own, and long loops inside systems are still divided.
fn use_few_threads(app: &mut App) {
    fn one_thread(schedule: &mut Schedule) {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    app.edit_schedule(First, one_thread)
        .edit_schedule(PreUpdate, one_thread)
        .edit_schedule(Update, one_thread)
        .edit_schedule(PostUpdate, one_thread)
        .edit_schedule(Last, one_thread);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .edit_schedule(ExtractSchedule, one_thread)
            .edit_schedule(Render, one_thread)
            .edit_schedule(RenderGraph, one_thread)
            .edit_schedule(Core3d, one_thread);
    }
}
