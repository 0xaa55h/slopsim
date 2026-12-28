//! Shows what a click would do, points at what is selected and draws the way of its train.

use super::area_view::AreaPlugin;
use super::glow::{Glow, GlowPlugin, Glows};
use super::scene::{Ghost, Mark, Preview};
use super::train_tool::{cut, end_of, way_back};
use super::{Changes, Hands, Land, Selection, Tools, ToolsSystems, changes_of};
use crate::camera_rig::{CameraRig, CameraRigSystems, Sight};
use crate::detail::Detail;
use crate::film::Film;
use crate::landscape::ghosts_of;
use crate::model::Part;
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use crate::settings::Settings;
use crate::stations::build_building;
use crate::tracks::overhead_model::POLE_HEIGHT;
use crate::tracks::{Ends, TracksSystems, sweep, to_world};
use crate::vehicles::{self, model_of};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use sim::signals::{Lamp, SignalAspect};
use sim::stations::StationBuilding;
use sim::tracks::{TrackCurve, TrackTravel};
use sim::trains::{Car, Order, Stance};
use std::f32::consts::PI;

/// Metres from the ground to the way of the selected train, and how wide it is drawn.
const TRIP_HEIGHT: f32 = 0.62;
const TRIP_WIDTH: f32 = 1.2;

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((GlowPlugin, AreaPlugin))
            .init_resource::<Hint>()
            .init_resource::<Preview>()
            .init_resource::<Numbers>()
            .init_resource::<OrderPoints>()
            .add_systems(Startup, add_pointer)
            .add_systems(
                Update,
                (plan, show_marks, show_ghost, point_at_selected, show_trip, show_orders, place_numbers)
                    .chain()
                    .after(ToolsSystems)
                    .after(TracksSystems)
                    .after(CameraRigSystems),
            );
    }
}

/// What is said beside the mouse, and where that is.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Hint {
    pub text: String,
    pub mouse: Vec2,
}

/// The numbers of the points the selected train goes to, and where they are on the screen.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Numbers(pub Vec<(usize, Vec2)>);

/// Everything a preview depends on, besides the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    mouse: Option<Vec2>,
    sight: Sight,
    is_ctrl: bool,
    is_shift: bool,
    network: Version,
    control: Version,
    fleet: u64,
    changes: Changes,
}

fn plan(
    hands: Hands,
    tools: Res<Tools>,
    railway: Res<Railway>,
    view: Single<(&CameraRig, &Camera)>,
    (land, film): (Land, Res<Film>),
    mut preview: ResMut<Preview>,
    mut hint: ResMut<Hint>,
    settings: Res<Settings>,
    mut seen: Local<Option<Seen>>,
) {
    if film.is_on() {
        *seen = None;
        preview.set_if_neq(Preview::default());
        hint.set_if_neq(Hint::default());
        return;
    }
    let (rig, camera) = *view;
    let Some(screen) = camera.logical_viewport_size() else { return };
    let mouse = hands.mouse.on_map();
    let fleet = &railway.fleet;
    let now = Seen {
        mouse,
        sight: rig.sight(screen),
        is_ctrl: hands.is_ctrl(),
        is_shift: hands.is_shift(),
        network: railway.network_version(),
        control: railway.control_version(),
        fleet: fleet.revision(),
        changes: changes_of(fleet),
    };
    if *seen == Some(now) && !tools.is_changed() {
        return;
    }
    *seen = Some(now);
    let mut next = Preview::default();
    let text = mouse.map(|at| tools.preview(fleet, &hands.scene(at, rig, screen, &land), &mut next));
    preview.set_if_neq(next);
    hint.set_if_neq(Hint { text: settings.keys.fill_in(&text.unwrap_or_default()), mouse: mouse.unwrap_or_default() });
}

/// What stands for the ghost in the world.
enum ShownGhost {
    Train(Vec<vehicles::Shown>),
    Building((StationBuilding, f32, String), Entity),
    Other(Entity),
}

fn show_marks(
    preview: Res<Preview>,
    glows: Res<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut shown: Local<Vec<Entity>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    if !preview.is_changed() {
        return;
    }
    redraw.write(RequestRedraw);
    for mark in shown.drain(..) {
        commands.entity(mark).despawn();
    }
    for mark in &preview.marks {
        let (mesh, glow, place) = draw(mark);
        let look = (Mesh3d(meshes.add(mesh)), glows.material(glow), Transform::from_translation(place));
        shown.push(commands.spawn((Name::new("Mark"), look, NotShadowCaster)).id());
    }
}

fn show_ghost(preview: Res<Preview>, mut scenery: Scenery, mut shown: Local<Option<ShownGhost>>) {
    if !preview.is_changed() {
        return;
    }
    let before = shown.take();
    // A building stays the same model wherever it is, as it takes long to build.
    if let (Some(ShownGhost::Building(look, model)), Some(Ghost::Building(building, floor, name))) =
        (&before, &preview.ghost)
        && *look == (at_origin(building), *floor, name.clone())
    {
        scenery.move_to(*model, frame_of(building));
        *shown = before;
        return;
    }
    match before {
        Some(ShownGhost::Train(vehicles)) => vehicles.into_iter().for_each(|v| v.remove(&mut scenery)),
        Some(ShownGhost::Building(_, model) | ShownGhost::Other(model)) => scenery.remove(model),
        None => {}
    }
    *shown = preview.ghost.as_ref().map(|ghost| match ghost {
        Ghost::Train(vehicles) => {
            let add = |(car, stance, is_raised): &(Car, Stance, bool)| {
                let shown = vehicles::Shown::add(model_of(car.vehicle), vehicles::stand(stance), &mut scenery);
                shown.raise(*is_raised, &mut scenery);
                shown.load(car.is_loaded, &mut scenery);
                shown
            };
            ShownGhost::Train(vehicles.iter().map(add).collect())
        }
        Ghost::Signal(look, place) => {
            let place = Transform::from_matrix(Mat4::from(*place));
            let model = scenery.add_movable("SignalGhost", &look.model().solid, place);
            if let Some(lights) = look.lights(&SignalAspect { blue: Lamp::On, ..SignalAspect::STOP }) {
                scenery.dress(model, lights);
            }
            ShownGhost::Other(model)
        }
        Ghost::Building(building, floor, name) => {
            let look = (at_origin(building), *floor, name.clone());
            let model = scenery.add("BuildingGhost", Part::all(build_building(&look.0, *floor, name)));
            scenery.move_to(model, frame_of(building));
            ShownGhost::Building(look, model)
        }
        Ghost::Plants(plants) => ShownGhost::Other(scenery.add("PlantGhosts", ghosts_of(plants))),
    });
}

/// Its number, place and direction do not matter to its model.
fn at_origin(building: &StationBuilding) -> StationBuilding {
    StationBuilding { id: 0, place: Vec2::ZERO, facing: 0.0, station_id: 0, ..*building }
}

fn frame_of(building: &StationBuilding) -> Transform {
    Transform::from_translation(to_world(building.place, 0.0)).with_rotation(Quat::from_rotation_y(-building.facing))
}

/// A mark's shape, its paint and where it goes.
fn draw(mark: &Mark) -> (Mesh, Glow, Vec3) {
    match mark {
        Mark::Ribbon { curves, glow, width, height } => (ribbon(curves, *width, *height), *glow, Vec3::ZERO),
        Mark::Disc(middle, height) => (Cylinder::new(1.4, 0.05).into(), Glow::Picked, to_world(*middle, *height)),
        Mark::Ring { centre, radius, width, glow } => {
            let ring = Torus::new(radius - width, *radius).mesh().minor_resolution(4).major_resolution(48);
            (ring.build(), *glow, to_world(*centre, 0.3))
        }
        Mark::Post(foot, glow) => {
            (Cuboid::new(0.9, POLE_HEIGHT, 0.9).into(), *glow, to_world(*foot, POLE_HEIGHT / 2.0))
        }
    }
}

fn ribbon(curves: &[TrackCurve], width: f32, height: f32) -> Mesh {
    let outline = [Vec2::new(-width / 2.0, height), Vec2::new(width / 2.0, height)];
    sweep(curves, Ends::Open, &[&outline]).into_mesh()
}

/// Floats above what is selected.
#[derive(Component)]
struct Pointer;

fn add_pointer(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, glows: Res<Glows>) {
    let mesh: Mesh = Cone::new(1.3, 2.2).mesh().resolution(4).build();
    commands.spawn((
        Name::new("Pointer"),
        Pointer,
        Mesh3d(meshes.add(mesh.rotated_by(Quat::from_rotation_x(PI)))),
        glows.material(Glow::Pointer),
        NotShadowCaster,
        Visibility::Hidden,
    ));
}

fn point_at_selected(
    tools: Res<Tools>,
    railway: Res<Railway>,
    film: Res<Film>,
    pointer: Single<(&mut Transform, &mut Visibility), With<Pointer>>,
) {
    if !tools.is_changed() && !railway.is_changed() && !film.is_changed() {
        return;
    }
    let fleet = &railway.fleet;
    let height = match tools.selection {
        Selection::Signal(_) => 9.0,
        Selection::Platform(_) => 8.0,
        Selection::Building(_) | Selection::Station(_) => 17.0,
        Selection::Nothing | Selection::Train(..) => 7.0,
    };
    let place = if film.is_on() { None } else { tools.selection.place(fleet).map(|place| to_world(place, height)) };
    let (mut transform, mut visibility) = pointer.into_inner();
    visibility.set_if_neq(if place.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(place) = place {
        transform.set_if_neq(Transform::from_translation(place));
    }
}

/// The way of the selected train as it is drawn now.
#[derive(Default)]
struct ShownTrip {
    /// Everything but the first segment.
    rest: Option<Entity>,
    path: Vec<TrackTravel>,
    stop: f32,
    /// What is left of the first segment. It gets shorter as the train goes.
    start: Option<Entity>,
    from: f32,
}

fn show_trip(
    tools: Res<Tools>,
    railway: Res<Railway>,
    glows: Res<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut shown: Local<ShownTrip>,
) {
    if !tools.is_changed() && !railway.is_changed() {
        return;
    }
    let (fleet, network) = (&railway.fleet, railway.network());
    let train = match tools.selection.still_in(fleet) {
        Selection::Train(id, _) => Some(fleet.train(id)),
        _ => None,
    };
    let trip = train.and_then(|train| Some((train.trip()?, train.front())));
    let (path, stop, from) = trip.map_or((&[][..], 0.0, 0.0), |(trip, from)| (&trip.path[..], trip.stop, from));
    let is_same = shown.path == path && shown.stop == stop;
    if is_same && shown.from == from {
        return;
    }
    let mut draw = |mut curves: Vec<TrackCurve>| {
        curves.retain(|curve| network.map().has(curve.point_at(curve.length / 2.0), 0.0));
        let look = |mesh| {
            (Name::new("Trip"), Mesh3d(mesh), glows.material(Glow::Guide), NotShadowCaster, Detail::from_above())
        };
        (!curves.is_empty()).then(|| commands.spawn(look(meshes.add(ribbon(&curves, TRIP_WIDTH, TRIP_HEIGHT)))).id())
    };
    let end_of = |i: usize| if i + 1 == path.len() { stop } else { f32::INFINITY };
    let start = path.first().and_then(|first| cut(network, *first, from, end_of(0)));
    let mut gone = vec![std::mem::replace(&mut shown.start, draw(start.into_iter().collect()))];
    if !is_same {
        let rest = path.iter().enumerate().skip(1).filter_map(|(i, travel)| cut(network, *travel, 0.0, end_of(i)));
        gone.push(std::mem::replace(&mut shown.rest, draw(rest.collect())));
        (shown.path, shown.stop) = (path.to_vec(), stop);
    }
    shown.from = from;
    for gone in gone.into_iter().flatten() {
        commands.entity(gone).despawn();
    }
}

/// Where the selected train goes one after another, if there is more than its trip.
#[derive(Resource, Debug, Default, PartialEq)]
struct OrderPoints(Vec<Vec2>);

/// The ways of the selected train after its trip, as they are drawn now.
#[derive(Default)]
struct ShownOrders {
    /// The train, the end of its trip, what it does then, and the track it is on.
    of: Option<(i32, f32, Option<TrackTravel>, Vec<Order>, Version)>,
    ways: Option<Entity>,
    /// Where its trip and those ways end.
    ends: Vec<Vec2>,
}

fn show_orders(
    tools: Res<Tools>,
    railway: Res<Railway>,
    glows: Res<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut shown: Local<ShownOrders>,
    mut points: ResMut<OrderPoints>,
) {
    if !tools.is_changed() && !railway.is_changed() {
        return;
    }
    let (fleet, network) = (&railway.fleet, railway.network());
    let train = match tools.selection.still_in(fleet) {
        Selection::Train(id, _) => Some(fleet.train(id)).filter(|train| !train.orders().is_empty()),
        _ => None,
    };
    let of = train.and_then(|train| {
        let trip = train.trip()?;
        let orders = train.orders().to_vec();
        Some((train.id(), trip.stop, trip.path.last().copied(), orders, railway.network_version()))
    });
    if shown.of == of {
        return;
    }
    let mut ways = Vec::new();
    shown.ends.clear();
    if let Some((id, stop, ..)) = &of
        && let Some(trip) = fleet.train(*id).trip()
    {
        shown.ends.push(end_of(network, &trip.path, *stop));
        for plan in fleet.plan_orders(*id) {
            if plan.path.is_empty() {
                break;
            }
            shown.ends.push(end_of(network, &plan.path, plan.stop));
            ways.extend(way_back(network, &plan, plan.length));
        }
    }
    let look =
        |mesh| (Name::new("Orders"), Mesh3d(mesh), glows.material(Glow::Guide), NotShadowCaster, Detail::from_above());
    let new = (!ways.is_empty()).then(|| commands.spawn(look(meshes.add(ribbon(&ways, TRIP_WIDTH, TRIP_HEIGHT)))).id());
    if let Some(gone) = std::mem::replace(&mut shown.ways, new) {
        commands.entity(gone).despawn();
    }
    shown.of = of;
    points.set_if_neq(OrderPoints(shown.ends.clone()));
}

fn place_numbers(
    points: Res<OrderPoints>,
    preview: Res<Preview>,
    film: Res<Film>,
    view: Single<(&CameraRig, &Camera)>,
    mut numbers: ResMut<Numbers>,
) {
    let (rig, camera) = *view;
    let Some(screen) = camera.logical_viewport_size() else { return };
    let sight = rig.sight(screen);
    let further = points.0.iter().enumerate().map(|(i, place)| (i + 1, *place)).chain(preview.points.iter().copied());
    let seen = further.map(|(number, place)| (number, sight.pixel_of(to_world(place, TRIP_HEIGHT))));
    numbers.set_if_neq(Numbers(if film.is_on() { Vec::new() } else { seen.collect() }));
}
