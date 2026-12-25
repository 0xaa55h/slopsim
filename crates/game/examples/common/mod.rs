//! What pictures and measurements have in common: scenes, and a view that no window manager resizes.

pub mod measure;
pub mod player;
pub mod scenes;
mod trains;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PresentMode;
use bevy::winit::WinitSettings;
use game::GamePlugin;
use game::camera_rig::CameraRig;
use game::clock::Clock;

/// What the camera draws to.
#[derive(Resource)]
pub struct Canvas(pub Handle<Image>);

/// When the game itself would draw, and not as often as it can.
#[derive(Resource)]
pub struct InPlay(pub WinitSettings);

/// The game, drawing as fast as it can to a picture of this size.
pub fn app(width: u32, height: u32) -> App {
    let mut app = App::new();
    app.add_plugins(GamePlugin { present_mode: PresentMode::AutoNoVsync });
    let in_play = InPlay(app.world().resource::<WinitSettings>().clone());
    app.insert_resource(in_play)
        .insert_resource(WinitSettings::continuous())
        // Pictures are of one moment.
        .insert_resource(Clock::stopped());
    let canvas = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    let canvas = app.world_mut().resource_mut::<Assets<Image>>().add(canvas);
    app.insert_resource(Canvas(canvas)).add_systems(Startup, use_canvas);
    app
}

fn use_canvas(mut commands: Commands, canvas: Res<Canvas>, camera: Single<Entity, With<CameraRig>>) {
    commands.entity(*camera).insert(RenderTarget::Image(canvas.0.clone().into()));
}
