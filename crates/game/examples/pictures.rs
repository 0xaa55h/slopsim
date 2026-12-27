//! Takes pictures of the demo scenes, to be compared by eye before and after a change:
//! cargo run --example pictures -- /some/folder [beginnings of names]

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;

use bevy::camera::{Camera3dDepthLoadOp, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::view::{DebandDither, Tonemapping};
use common::Canvas;
use common::scenes::{self, Scene, View};
use game::camera_rig::{CameraRig, plain_exposure};
use game::scenery::Scenery;
use std::collections::VecDeque;
use std::path::PathBuf;

const WIDTH: u32 = 1152;
const HEIGHT: u32 = 648;
/// Frames until everything new has been sent to the graphics card, and shaders have been made.
const FIRST_WAIT: u32 = 240;
const WAIT: u32 = 20;

struct Shot {
    name: &'static str,
    /// What to change to before.
    scene: Option<Scene>,
    view: View,
}

#[derive(Resource)]
struct Shots {
    left: VecDeque<Shot>,
    folder: PathBuf,
    wait: u32,
    is_taken: bool,
    quarters_turned: i32,
    has_filmed: bool,
    has_flattened: bool,
    /// Set up for the scene shown now, besides its railway.
    props: Vec<Entity>,
}

#[derive(Component)]
struct FilmCamera;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().map(PathBuf::from).expect("a folder for the pictures");
    let wanted: Vec<_> = arguments.collect();
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let mut app = common::app(WIDTH, HEIGHT);
    app.insert_resource(Shots {
        left: shots(&wanted),
        folder,
        wait: FIRST_WAIT,
        is_taken: true,
        quarters_turned: 0,
        has_filmed: false,
        has_flattened: false,
        props: Vec::new(),
    })
    .add_systems(Startup, add_film_camera)
    .add_systems(First, take)
    .run();
}

fn shots(wanted: &[String]) -> VecDeque<Shot> {
    let mut shots = VecDeque::new();
    for scene in scenes::all() {
        let views =
            scene.views.iter().filter(|(name, _)| wanted.is_empty() || wanted.iter().any(|w| name.starts_with(w)));
        for (i, (name, view)) in views.enumerate() {
            shots.push_back(Shot { name, scene: (i == 0).then(|| scene.clone()), view: *view });
        }
    }
    shots
}

fn add_film_camera(mut commands: Commands, canvas: Res<Canvas>) {
    commands.spawn((
        FilmCamera,
        Camera3d { depth_load_op: Camera3dDepthLoadOp::Clear(0.0), ..default() },
        Camera { is_active: false, ..default() },
        RenderTarget::Image(canvas.0.clone().into()),
        Msaa::Sample4,
        Tonemapping::None,
        DebandDither::Disabled,
        plain_exposure(),
    ));
}

type Above<'w, 's> = Single<'w, 's, &'static mut Camera, (With<CameraRig>, Without<FilmCamera>)>;
type Film<'w, 's> =
    Single<'w, 's, (&'static mut Camera, &'static mut Projection, &'static mut Transform), With<FilmCamera>>;

/// Moves the camera, and in the next turn takes the picture.
fn take(world: &mut World) {
    let mut shots = world.remove_resource::<Shots>().expect("it is always put back");
    if shots.wait > 0 {
        shots.wait -= 1;
    } else if !shots.is_taken {
        let path = shots.folder.join(format!("{}.png", shots.left[0].name));
        let canvas = world.resource::<Canvas>().0.clone();
        world.spawn(Screenshot::image(canvas)).observe(save_to_disk(path));
        shots.left.pop_front();
        (shots.is_taken, shots.wait) = (true, WAIT);
    } else if let Some(shot) = shots.left.front_mut() {
        let (scene, view) = (shot.scene.take(), shot.view);
        let is_film = !matches!(view, View::Above { .. });
        let is_flat = matches!(view, View::Flat { .. });
        // The first film and the first flat view need shaders of their own, and turning takes a while.
        let is_turned = matches!(view, View::Above { quarters, .. } if quarters != shots.quarters_turned);
        let is_new = scene.is_some() || is_turned || is_film && !shots.has_filmed || is_flat && !shots.has_flattened;
        if let Some(scene) = scene {
            let railway = (scene.railway)();
            let mut rigs = world.query::<&mut CameraRig>();
            rigs.iter_mut(world).for_each(|mut rig| rig.enter(railway.map(), None));
            world.insert_resource(railway);
            let gone = std::mem::take(&mut shots.props);
            shots.props = world.run_system_cached_with(set_up, (gone, scene.props)).expect("a scene can be set up");
        }
        world.run_system_cached_with(look, (view, shots.quarters_turned)).expect("both cameras are there");
        if let View::Above { quarters, .. } = view {
            shots.quarters_turned = quarters;
        }
        shots.has_filmed |= is_film;
        shots.has_flattened |= is_flat;
        (shots.is_taken, shots.wait) = (false, if is_new { FIRST_WAIT } else { WAIT * 3 });
    } else {
        world.write_message(AppExit::Success);
    }
    world.insert_resource(shots);
}

fn set_up(In((gone, props)): In<(Vec<Entity>, scenes::Props)>, mut scenery: Scenery) -> Vec<Entity> {
    for prop in gone {
        scenery.remove(prop);
    }
    props(&mut scenery)
}

fn look(In((view, quarters_turned)): In<(View, i32)>, rig: Single<&mut CameraRig>, mut above: Above, film: Film) {
    let mut rig = rig.into_inner();
    let (mut film, mut projection, mut transform) = film.into_inner();
    let is_film = !matches!(view, View::Above { .. });
    (above.is_active, film.is_active) = (!is_film, is_film);
    match view {
        View::Above { focus, size, quarters } => {
            rig.jump_to(focus, Some(size));
            rig.rotate_quarter(quarters - quarters_turned);
        }
        View::Film { from, to, lens } => {
            // Then everything is shown as from nearby, and enough grass.
            rig.jump_to(from.xz(), Some(73.0));
            *projection = Projection::Perspective(PerspectiveProjection {
                fov: lens.to_radians(),
                aspect_ratio: WIDTH as f32 / HEIGHT as f32,
                near: 0.05,
                far: 4000.0,
                ..default()
            });
            *transform = Transform::from_translation(from).looking_at(to, Vec3::Y);
        }
        View::Flat { middle, distance, width } => {
            rig.jump_to(middle.xz(), Some(73.0));
            *projection = Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedHorizontal { viewport_width: width },
                near: 0.05,
                far: 4000.0,
                ..OrthographicProjection::default_3d()
            });
            *transform = Transform::from_translation(middle + Vec3::Z * distance).looking_at(middle, Vec3::Y);
        }
    }
}
