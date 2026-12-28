//! Draws every vehicle from both sides for the interface, all to the same scale. Run it from the
//! project folder after changing a model:
//! cargo run --example vehicle_pictures -- assets/icons/vehicles

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{RenderTarget, ScalingMode};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::view::{DebandDither, Tonemapping};
use game::camera_rig::plain_exposure;
use game::scenery::Scenery;
use game::ui::PICTURE_HEIGHT;
use game::vehicles::{model_of, stand};
use sim::tracks::RAIL_TOP;
use sim::trains::{Car, Stance, every_vehicle};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::path::PathBuf;

/// Pixels for each metre.
const SCALE: f32 = 16.0;
/// Drawn larger and then reduced, for smooth edges.
const REDUCED: u32 = 4;
/// Nothing else is seen here, and nothing here is seen elsewhere.
const LAYER: RenderLayers = RenderLayers::layer(7);
/// Frames until the first vehicle is there, as its shaders have to be made, and until each other picture is.
const FIRST_WAIT: u32 = 240;
const WAIT: u32 = 10;

#[derive(Resource)]
struct Album {
    /// Each with the side that is seen, 1 for the left one and -1 for the right one.
    left: VecDeque<(Car, f32)>,
    folder: PathBuf,
    wait: u32,
    is_ready: bool,
    shown: Vec<Entity>,
}

#[derive(Component)]
struct Photographer;

fn main() {
    let folder = std::env::args_os().nth(1).map(PathBuf::from).expect("a folder for the pictures");
    assert!(folder.is_dir(), "{} is not a folder", folder.display());
    let empty = every_vehicle().map(Car::new);
    let loaded = every_vehicle().filter(|vehicle| vehicle.load.is_some()).map(Car::loaded);
    let left = empty.chain(loaded).flat_map(|car| [(car, 1.0), (car, -1.0)]).collect();
    common::app(64, 64)
        .insert_resource(Album { left, folder, wait: 0, is_ready: false, shown: Vec::new() })
        .add_systems(Startup, set_up)
        .add_systems(First, take)
        .run();
}

fn set_up(mut commands: Commands) {
    commands.spawn((
        Photographer,
        Camera3d::default(),
        Camera { order: 1, is_active: false, clear_color: Color::NONE.into(), ..default() },
        // The same as over the map, for a sky of 0.6 and a sun of 0.9.
        AmbientLight { color: Color::WHITE, brightness: 1.28, ..default() },
        Msaa::Sample4,
        Tonemapping::None,
        DebandDither::Disabled,
        plain_exposure(),
        LAYER,
    ));
    commands.spawn((
        Photographer,
        DirectionalLight { illuminance: 0.88 * PI, shadow_maps_enabled: false, ..default() },
        LAYER,
    ));
}

fn take(world: &mut World) {
    let mut album = world.remove_resource::<Album>().expect("it is always put back");
    if album.wait > 0 {
        // Its parts only exist by now.
        for &part in &album.shown {
            put_on_layer(world, part);
        }
        album.wait -= 1;
    } else if album.is_ready {
        let (car, side) = album.left.pop_front().expect("it was shown");
        let name = if side > 0.0 { "left" } else { "right" };
        let path = album.folder.join(format!("{}_{name}.png", car.picture()));
        let mut cameras = world.query_filtered::<&RenderTarget, With<Photographer>>();
        let target = cameras.single(world).expect("there is one camera").as_image().expect("it draws a picture");
        let picture = Screenshot::image(target.clone());
        world.spawn(picture).observe(move |taken: On<ScreenshotCaptured>| {
            reduced(&taken.image).try_into_dynamic().expect("it has colours").save(&path).expect("it can be written");
        });
        (album.is_ready, album.wait) = (false, WAIT);
    } else if let Some(&(car, side)) = album.left.front() {
        let wait = if album.shown.is_empty() { FIRST_WAIT } else { WAIT };
        let gone = std::mem::take(&mut album.shown);
        album.shown = world.run_system_cached_with(show, (gone, car, side)).expect("it can be shown");
        (album.is_ready, album.wait) = (true, wait);
    } else {
        world.write_message(AppExit::Success);
    }
    world.insert_resource(album);
}

fn put_on_layer(world: &mut World, thing: Entity) {
    world.entity_mut(thing).insert(LAYER);
    let children: Vec<_> = world.get::<Children>(thing).into_iter().flatten().copied().collect();
    children.into_iter().for_each(|child| put_on_layer(world, child));
}

fn show(
    In((gone, car, side)): In<(Vec<Entity>, Car, f32)>,
    mut scenery: Scenery,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(Entity, &mut Camera, &mut Transform), With<Photographer>>,
    light: Single<&mut Transform, (With<DirectionalLight>, With<Photographer>, Without<Camera>)>,
    mut commands: Commands,
) -> Vec<Entity> {
    gone.into_iter().for_each(|thing| scenery.remove(thing));
    // The model faces left, so the camera to the south sees its left side.
    let vehicle = car.vehicle;
    let pivot = Vec2::new(vehicle.pivot_spacing / 2.0, 0.0);
    let stance = Stance { front: -pivot, front_heading: PI, rear: pivot, rear_heading: PI, segment_id: 0 };
    let [body, front, rear] = stand(&stance);
    let model = model_of(vehicle);
    let body = scenery.add_movable("Vehicle", &model.body, body);
    if let Some(pantograph) = &model.pantograph {
        scenery.dress(body, &pantograph.lowered);
    }
    if let Some(load) = &model.load {
        scenery.dress(body, if car.is_loaded { &load.full } else { &load.empty });
    }
    let bogies = [front, rear].map(|place| scenery.add_movable("Bogie", model.bogie, place));

    let size = (Vec2::new(vehicle.length, PICTURE_HEIGHT) * SCALE).round().as_uvec2() * REDUCED;
    let picture = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    let (entity, mut camera, mut transform) = camera.into_inner();
    camera.is_active = true;
    commands.entity(entity).insert((
        RenderTarget::Image(images.add(picture).into()),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: PICTURE_HEIGHT },
            ..OrthographicProjection::default_3d()
        }),
    ));
    let middle = Vec3::Y * (RAIL_TOP + PICTURE_HEIGHT / 2.0);
    *transform = Transform::from_translation(middle + Vec3::Z * side * 20.0).looking_at(middle, Vec3::Y);
    *light.into_inner() = Transform::from_xyz(0.0, 25.0, side * 25.0).looking_at(Vec3::ZERO, Vec3::Y);
    [body].into_iter().chain(bogies).collect()
}

/// Makes one pixel out of many. What was drawn at the edges has been mixed with nothing, so its colour
/// is darker by as much as it lets through.
fn reduced(large: &Image) -> Image {
    let size = large.size() / REDUCED;
    let mut small = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    small.sampler = ImageSampler::Default;
    for y in 0..size.y {
        for x in 0..size.x {
            let inside = (0..REDUCED * REDUCED).map(|i| (x * REDUCED + i % REDUCED, y * REDUCED + i / REDUCED));
            let colors = inside.map(|(x, y)| large.get_color_at(x, y).expect("it is inside").to_linear().to_vec4());
            let sum: Vec4 = colors.sum();
            let color =
                if sum.w > 0.0 { (sum.truncate() / sum.w).extend(sum.w / (REDUCED * REDUCED) as f32) } else { sum };
            small.set_color_at(x, y, LinearRgba::from_vec4(color).into()).expect("it is inside");
        }
    }
    small
}
