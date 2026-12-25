//! What pictures and measurements have in common: scenes, and a view that no window manager resizes.

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PresentMode;
use bevy::winit::WinitSettings;
use game::GamePlugin;
use game::camera_rig::CameraRig;
use game::railway::Railway;
use sim::math::vec2;
use sim::signals::SignalType;
use sim::tracks::{Catenary, Sleepers, TrackBed, TrackEquipment, planner};
use std::f32::consts::PI;
use std::path::Path;

/// What the camera draws to.
#[derive(Resource)]
pub struct Canvas(pub Handle<Image>);

/// The game, drawing as fast as it can to a picture of this size.
pub fn app(width: u32, height: u32) -> App {
    let mut app = App::new();
    app.add_plugins(GamePlugin { present_mode: PresentMode::AutoNoVsync }).insert_resource(WinitSettings::continuous());
    let canvas = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    let canvas = app.world_mut().resource_mut::<Assets<Image>>().add(canvas);
    app.insert_resource(Canvas(canvas)).add_systems(Startup, use_canvas);
    app
}

fn use_canvas(mut commands: Commands, canvas: Res<Canvas>, camera: Single<Entity, With<CameraRig>>) {
    commands.entity(*camera).insert(RenderTarget::Image(canvas.0.clone().into()));
}

/// The main station of Jihlava with its trains.
pub fn jihlava() -> Railway {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/jihlava_start.json");
    let text = std::fs::read_to_string(path).expect("the reference data is there");
    Railway::read(&text).expect("it is a saved game").0
}

/// Track of every kind.
#[allow(dead_code)]
pub fn sample_station() -> Railway {
    let mut railway = Railway::default();
    let dc = TrackEquipment::wired(Catenary::Dc3kV).with_etcs();
    let ac = TrackEquipment { bed: TrackBed::Slab, ..TrackEquipment::wired(Catenary::Ac25kV).with_etcs() };
    let old = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
    let mut lay = |from: (f32, f32), to: (f32, f32), equipment| {
        railway.fleet.edit(|network| {
            let start = network.anchor_at(vec2(from.0, from.1), 1.0);
            let end = network.anchor_at(vec2(to.0, to.1), 1.0);
            let plan = planner::plan(network, &start, &end, false);
            assert!(plan.is_valid(), "{from:?} to {to:?}: {:?}", plan.problem);
            network.build(start, end, plan.curves, equipment);
        });
    };
    lay((-200.0, 0.0), (100.0, 0.0), dc);
    lay((-200.0, 5.0), (100.0, 5.0), ac);
    lay((100.0, 0.0), (300.0, 80.0), dc);
    lay((100.0, 5.0), (296.0, 83.5), ac);
    lay((-40.0, 0.0), (40.0, 5.0), dc);
    lay((-60.0, 0.0), (20.0, -16.0), old);
    lay((20.0, -16.0), (120.0, -40.0), old);
    for i in 0..4 {
        let z = 40.0 + i as f32 * 5.0;
        lay((-200.0, z), (-60.0, z), ac);
    }
    railway
}

/// The same with signals on its gantries, which stand where the signals need them.
#[allow(dead_code)]
pub fn sample_station_with_signals() -> Railway {
    let mut railway = sample_station();
    let mut hang = |x, z, heading, kind, speed| {
        railway.fleet.edit(|network| {
            let anchor = network.anchor_at(vec2(x, z), 1.0);
            network.place_signal(&anchor, heading, kind, speed, true);
        });
    };
    hang(-105.0, 45.0, 0.0, SignalType::Exit, 0);
    hang(-105.0, 50.0, 0.0, SignalType::Entry, 0);
    hang(-105.0, 50.0, PI, SignalType::Block, 0);
    hang(-105.0, 55.0, 0.0, SignalType::SpeedBoard, 120);
    hang(-150.0, 5.0, 0.0, SignalType::Exit, 0);
    railway
}
