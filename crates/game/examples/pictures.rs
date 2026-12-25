//! Takes the same pictures as the C# version did for tests/golden/pictures:
//! cargo run --example pictures -- /some/folder

mod common;

use bevy::camera::{Camera3dDepthLoadOp, RenderTarget};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::view::{DebandDither, Tonemapping};
use common::Canvas;
use game::camera_rig::{CameraRig, plain_exposure};
use game::railway::Railway;
use std::collections::VecDeque;
use std::path::PathBuf;

const WIDTH: u32 = 1152;
const HEIGHT: u32 = 648;
/// Frames until everything new has been sent to the graphics card, and shaders have been made.
const FIRST_WAIT: u32 = 240;
const WAIT: u32 = 20;

enum Camera {
    Above { focus: Vec2, size: f32, quarters: i32 },
    Film { from: Vec3, to: Vec3, lens: f32 },
}

struct Shot {
    name: &'static str,
    /// Which railway to change to before.
    railway: Option<fn() -> Railway>,
    camera: Camera,
}

#[derive(Resource)]
struct Shots {
    left: VecDeque<Shot>,
    folder: PathBuf,
    wait: u32,
    is_taken: bool,
    quarters_turned: i32,
    has_filmed: bool,
}

#[derive(Component)]
struct FilmCamera;

fn main() {
    let folder = std::env::args_os().nth(1).map(PathBuf::from).expect("a folder for the pictures");
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let mut app = common::app(WIDTH, HEIGHT);
    app.insert_resource(Shots {
        left: shots().into(),
        folder,
        wait: FIRST_WAIT,
        is_taken: true,
        quarters_turned: 0,
        has_filmed: false,
    })
    .add_systems(Startup, add_film_camera)
    .add_systems(First, take)
    .run();
}

fn shots() -> Vec<Shot> {
    let above = |name, x, z, size, quarters| Shot {
        name,
        railway: None,
        camera: Camera::Above { focus: Vec2::new(x, z), size, quarters },
    };
    let film = |name, from: [f32; 3], to: [f32; 3], lens| Shot {
        name,
        railway: None,
        camera: Camera::Film { from: from.into(), to: to.into(), lens },
    };
    let zoomed = |steps: i32| 90.0 * 1.15f32.powi(steps);
    let mut shots = vec![
        above("tracks_default", 0.0, 0.0, zoomed(0), 0),
        above("tracks_near", 0.0, 0.0, zoomed(-9), 0),
        above("tracks_ends", -185.0, 25.0, zoomed(-6), 0),
        above("tracks_far", 0.0, 0.0, zoomed(8), 0),
        above("tracks_gantry", -105.0, 48.0, zoomed(-6), 2),
        film("tracks_close_end", [-184.0, 3.0, 10.0], [-199.0, 5.0, 3.0], 50.0),
        film("tracks_close_poles", [-178.0, 2.5, 12.0], [-146.0, 5.0, 2.0], 50.0),
        film("tracks_close_gantry", [-125.0, 3.0, 47.5], [-105.0, 6.0, 48.5], 50.0),
        film("tracks_close_gantry_end", [-180.0, 6.0, 34.0], [-199.0, 5.0, 47.0], 50.0),
        film("tracks_close_bed_end", [-203.5, 1.8, -3.0], [-199.0, 0.3, 1.5], 50.0),
        film("tracks_close_concrete", [-190.0, 1.6, -2.2], [-187.0, 0.4, 0.4], 50.0),
        film("tracks_close_wood", [60.0, 2.2, -23.0], [64.0, 0.4, -27.0], 50.0),
        film("tracks_close_switch", [-52.0, 4.0, -6.0], [-42.0, 0.3, -1.5], 50.0),
        above("jihlava_start", -30.0, -60.0, 190.0, 0),
        above("jihlava_whole", -60.0, -300.0, 900.0, 0),
        above("jihlava_south", -20.0, 60.0, 130.0, 0),
        above("jihlava_north", -130.0, -600.0, 150.0, 0),
        above("jihlava_building", -20.0, -20.0, 60.0, 0),
        film("jihlava_near_throat", [66.0, 13.0, 262.0], [28.0, 0.0, 90.0], 55.0),
        film("jihlava_near_yard", [40.0, 12.0, -60.0], [-30.0, 0.0, -260.0], 55.0),
        film("jihlava_near_north", [-170.0, 16.0, -740.0], [-120.0, 0.0, -560.0], 55.0),
    ];
    shots[0].railway = Some(common::sample_station);
    shots[4].railway = Some(common::sample_station_with_signals);
    shots[13].railway = Some(common::jihlava);
    shots
}

fn add_film_camera(mut commands: Commands, canvas: Res<Canvas>) {
    commands.spawn((
        FilmCamera,
        Camera3d { depth_load_op: Camera3dDepthLoadOp::Clear(0.0), ..default() },
        bevy::camera::Camera { is_active: false, ..default() },
        RenderTarget::Image(canvas.0.clone().into()),
        Msaa::Sample4,
        Tonemapping::None,
        DebandDither::Disabled,
        plain_exposure(),
    ));
}

type Above<'w, 's> = Single<'w, 's, (&'static mut CameraRig, &'static mut bevy::camera::Camera), Without<FilmCamera>>;
type Film<'w, 's> = Single<
    'w,
    's,
    (&'static mut bevy::camera::Camera, &'static mut Projection, &'static mut Transform),
    With<FilmCamera>,
>;

fn take(
    mut commands: Commands,
    mut shots: ResMut<Shots>,
    canvas: Res<Canvas>,
    above: Above,
    film: Film,
    mut exit: MessageWriter<AppExit>,
) {
    if shots.wait > 0 {
        shots.wait -= 1;
        return;
    }
    if !shots.is_taken {
        let path = shots.folder.join(format!("{}.png", shots.left[0].name));
        commands.spawn(Screenshot::image(canvas.0.clone())).observe(save_to_disk(path));
        shots.left.pop_front();
        (shots.is_taken, shots.wait) = (true, WAIT);
        return;
    }
    let (mut quarters_turned, has_filmed) = (shots.quarters_turned, shots.has_filmed);
    let Some(shot) = shots.left.front() else {
        exit.write(AppExit::Success);
        return;
    };
    if let Some(railway) = shot.railway {
        commands.insert_resource(railway());
    }
    let (mut rig, mut above) = above.into_inner();
    let (mut film, mut projection, mut transform) = film.into_inner();
    let is_film = matches!(shot.camera, Camera::Film { .. });
    (above.is_active, film.is_active) = (!is_film, is_film);
    match shot.camera {
        Camera::Above { focus, size, quarters } => {
            rig.jump_to(focus, Some(size));
            rig.rotate_quarter(quarters - quarters_turned);
            quarters_turned = quarters;
        }
        Camera::Film { from, to, lens } => {
            // Then everything is shown as from nearby.
            rig.jump_to(from.xz(), Some(20.0));
            *projection = Projection::Perspective(PerspectiveProjection {
                fov: lens.to_radians(),
                aspect_ratio: WIDTH as f32 / HEIGHT as f32,
                near: 0.05,
                far: 4000.0,
                ..default()
            });
            *transform = Transform::from_translation(from).looking_at(to, Vec3::Y);
        }
    }
    // The first film needs shaders of its own.
    let is_new = shot.railway.is_some() || is_film && !has_filmed;
    let wait = if is_new { FIRST_WAIT } else { WAIT * 3 };
    (shots.is_taken, shots.wait) = (false, wait);
    (shots.quarters_turned, shots.has_filmed) = (quarters_turned, has_filmed || is_film);
}
