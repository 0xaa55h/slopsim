//! Watches a train through a camera with perspective, from several places. The rest of the
//! interface is hidden meanwhile.

mod sky;
mod stage;

use crate::camera_rig::{CameraRig, CameraRigSystems};
use crate::railway::Railway;
use crate::redraw::{FRAMES_AFTER, IsPreparing};
use crate::scenery::Scenery;
use crate::tools::ToolsSystems;
use crate::tracks::to_world;
use crate::vehicles::{Cab, Sway, cab_of, stand};
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use sim::math::{direction, min_by_key, right_of};
use sim::stations::ground_height_at;
use sim::trains::{Car, Fleet, Stance, Train};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shot {
    /// Goes through the others.
    #[default]
    Cut,
    Cab,
    Chase,
    Side,
    Trackside,
    Drone,
}

impl Shot {
    pub const ALL: [Self; 6] = [Self::Cut, Self::Cab, Self::Chase, Self::Side, Self::Trackside, Self::Drone];
}

/// What the first shot goes through, and for how many seconds.
const CUTS: [(Shot, f32); 5] =
    [(Shot::Trackside, 12.0), (Shot::Chase, 8.0), (Shot::Side, 9.0), (Shot::Cab, 9.0), (Shot::Drone, 10.0)];

/// Where a camera beside the track may stand, in metres to the right, best first.
const SIDESTEPS: [f32; 6] = [7.0, -7.0, 11.0, -11.0, 16.0, -16.0];
/// From beside the track the train is seen from afar through a long lens.
const LONG_LENS: f32 = 3.0;
/// How far the drone gets around the train, in radians per second.
const DRONE_SPEED: f32 = 0.12;
/// The longest a frame may take without anything being jumped over.
const LONGEST_FRAME: f32 = 0.1;

/// Where the camera of a film is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub place: Vec3,
    /// To the right of whoever looks through it.
    pub right: Vec3,
    /// How many times nearer things look than through the usual lens.
    pub closeness: f32,
}

/// The film that runs now, if any.
#[derive(Resource, Debug, Default)]
pub struct Film(Option<Reel>);

#[derive(Debug)]
struct Reel {
    train: i32,
    shot: Shot,
    /// Which of the cuts it is at.
    cut: usize,
    until_cut: f32,
    /// Where the camera beside the track stands, and how far before the train that was.
    spot: Option<(Vec3, f32)>,
    /// Where the drone is.
    angle: f32,
    /// None before the first picture.
    seat: Option<Seat>,
    curtain: Option<Curtain>,
}

/// Hides the scene until everything in it can be drawn. For the first film, shaders have to be made.
#[derive(Clone, Copy, Debug, Default)]
struct Curtain {
    frames: u32,
    seconds: f32,
}

/// Rather something half ready than nothing for longer than this.
const LONGEST_CURTAIN: f32 = 4.0;

impl Curtain {
    fn is_over(&mut self, seconds: f32, is_preparing: bool) -> bool {
        self.frames = if is_preparing { 0 } else { self.frames + 1 };
        self.seconds += seconds;
        self.frames > FRAMES_AFTER || self.seconds > LONGEST_CURTAIN
    }
}

impl Reel {
    fn begin_cut(&mut self) {
        self.until_cut = CUTS[self.cut].1;
        self.spot = None;
    }

    fn current_shot(&self) -> Shot {
        if self.shot == Shot::Cut { CUTS[self.cut].0 } else { self.shot }
    }

    fn pass(&mut self, seconds: f32) {
        self.angle += seconds * DRONE_SPEED;
        self.until_cut -= seconds;
        if self.shot == Shot::Cut && self.until_cut <= 0.0 {
            self.cut = (self.cut + 1) % CUTS.len();
            self.begin_cut();
        }
    }
}

impl Film {
    pub fn is_on(&self) -> bool {
        self.0.is_some()
    }

    /// Whether there is nothing to be seen yet.
    pub fn is_curtain_closed(&self) -> bool {
        self.0.as_ref().is_some_and(|reel| reel.curtain.is_some())
    }

    /// The number of the train it is about.
    pub fn train(&self) -> Option<i32> {
        self.0.as_ref().map(|reel| reel.train)
    }

    /// The shot the player has chosen.
    pub fn shot(&self) -> Option<Shot> {
        self.0.as_ref().map(|reel| reel.shot)
    }

    pub fn seat(&self) -> Option<Seat> {
        self.0.as_ref().and_then(|reel| reel.seat)
    }

    pub fn start(&mut self, train: i32) {
        let mut reel = Reel {
            train,
            shot: Shot::Cut,
            cut: 0,
            until_cut: 0.0,
            spot: None,
            angle: 0.0,
            seat: None,
            curtain: Some(Curtain::default()),
        };
        reel.begin_cut();
        self.0 = Some(reel);
    }

    pub fn show(&mut self, shot: Shot) {
        if let Some(reel) = &mut self.0 {
            reel.shot = shot;
            reel.begin_cut();
        }
    }

    pub fn stop(&mut self) {
        self.0 = None;
    }
}

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Film>()
            .add_plugins((sky::SkyPlugin, stage::StagePlugin))
            .add_systems(Update, roll.in_set(FilmSystems).after(ToolsSystems).after(CameraRigSystems));
    }
}

/// Afterwards the camera of a film is where it belongs.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FilmSystems;

/// The camera's place and its vertical angle of view in degrees.
type Aim = (Transform, f32);

fn roll(
    (railway, sway): (Res<Railway>, Res<Sway>),
    (time, is_preparing): (Res<Time<Real>>, Res<IsPreparing>),
    mut film: ResMut<Film>,
    camera: Single<(Entity, &mut Projection), With<CameraRig>>,
    mut transforms: Query<&mut Transform>,
    mut scenery: Scenery,
    mut cab_shown: Local<Option<(&'static Cab, Entity)>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let fleet = &railway.fleet;
    // It is over as well when all of the train has left the map.
    let is_there = |id: i32| {
        let train = fleet.trains().get(&id);
        train.is_some_and(|train| fleet.stances_of(train).iter().any(|at| railway.map().has(at.middle(), 0.0)))
    };
    let is_over = film.train().is_some_and(|id| !is_there(id));
    if is_over {
        film.stop();
        redraw.write(RequestRedraw);
    }
    let Some(reel) = &mut film.bypass_change_detection().0 else {
        if let Some((_, model)) = cab_shown.take() {
            scenery.remove(model);
        }
        return;
    };
    redraw.write(RequestRedraw);
    let seconds = time.delta_secs().min(LONGEST_FRAME);
    if reel.curtain.take_if(|curtain| curtain.is_over(seconds, is_preparing.get())).is_some() || reel.curtain.is_none()
    {
        reel.pass(seconds);
    }
    let train = fleet.train(reel.train);
    let shot = reel.current_shot();

    let cab = if shot == Shot::Cab { cab_ahead(fleet, train, &sway) } else { None };
    // The inside of the cab is there only while the camera is.
    if cab_shown.is_some_and(|(shown, _)| !cab.is_some_and(|(cab, _)| std::ptr::eq(shown, cab)))
        && let Some((_, model)) = cab_shown.take()
    {
        scenery.remove(model);
    }
    let (place, fov) = if let Some((cab, place)) = cab {
        let (_, model) = *cab_shown.get_or_insert_with(|| (cab, scenery.add_movable("Cab", &cab.model, place)));
        if let Ok(mut transform) = transforms.get_mut(model) {
            *transform = place;
        }
        (place * Transform::from_matrix(cab.eye.into()), 60.0)
    } else {
        aim(reel, fleet, train, shot)
    };

    let place = if shot == Shot::Cab { place * sway.of_head(leading_car(train)) } else { place };

    let (camera, mut projection) = camera.into_inner();
    let place = match reel.seat {
        // Where a train goes into a tunnel, the camera stays before it and looks after it.
        _ if shot == Shot::Cab || can_stand(&railway, place.translation) => place,
        Some(before) if can_stand(&railway, before.place) => {
            let stances = fleet.stances_of(train);
            let nearest = min_by_key(stances.iter().map(Stance::middle), |at| at.distance(before.place.xz()));
            let at = to_world(nearest.unwrap_or_default(), 2.6);
            Transform::from_translation(before.place).looking_at(at, Vec3::Y)
        }
        _ => before_tunnel(&railway, fleet.stances_of(train)[0].middle()).unwrap_or(place),
    };
    if let Ok(mut transform) = transforms.get_mut(camera) {
        *transform = place;
    }
    *projection =
        Projection::Perspective(PerspectiveProjection { fov: fov.to_radians(), near: 0.1, far: 5000.0, ..default() });
    let closeness = if shot == Shot::Trackside { LONG_LENS } else { 1.0 };
    reel.seat = Some(Seat { place: place.translation, right: *place.right(), closeness });
}

/// The view of the nearest tunnel, for a train that is just coming out of it.
fn before_tunnel(railway: &Railway, train: Vec2) -> Option<Transform> {
    let tunnels = railway.map().tunnels().into_iter().chain(railway.network().tunnels().iter().copied());
    let tunnel = min_by_key(tunnels, |tunnel| tunnel.portal.distance(train))?;
    let from = tunnel.portal + direction(tunnel.heading) * 38.0 + right_of(tunnel.heading) * (tunnel.half_width + 5.0);
    Some(Transform::from_translation(to_world(from, 4.0)).looking_at(to_world(tunnel.portal, 3.5), Vec3::Y))
}

/// Whether a camera is on the map there and not inside a hill.
fn can_stand(railway: &Railway, place: Vec3) -> bool {
    let at = place.xz();
    railway.map().has(at, 0.0) && !railway.network().obstacles().iter().any(|hill| hill.contains(at))
}

fn leading_car(train: &Train) -> &Car {
    let cars = train.cars();
    if train.is_reversed() { &cars[cars.len() - 1] } else { &cars[0] }
}

/// The cab at the leading end of a train and where it is, if the vehicle there has one.
fn cab_ahead(fleet: &Fleet, train: &Train, sway: &Sway) -> Option<(&'static Cab, Transform)> {
    let index = if train.is_reversed() { train.cars().len() - 1 } else { 0 };
    let (car, stance) = (&train.cars()[index], fleet.stances_of(train)[index]);
    let is_rear_first = car.is_turned != train.is_reversed();
    let [body, ..] = stand(&if car.is_turned { stance.turned() } else { stance });
    let turn = Quat::from_rotation_y(if is_rear_first { PI } else { 0.0 });
    Some((cab_of(car.vehicle, is_rear_first)?, body * sway.of(train, car) * Transform::from_rotation(turn)))
}

fn aim(reel: &mut Reel, fleet: &Fleet, train: &Train, shot: Shot) -> Aim {
    let stances = fleet.stances_of(train);
    let (first, last) = (stances[0], stances[stances.len() - 1]);
    let (lead, tail, way) = if train.is_reversed() { (last, first, -1.0) } else { (first, last, 1.0) };
    let along = |stance: &Stance| (stance.front - stance.rear).normalize() * way;
    let right = |ahead: Vec2| right_of(ahead.to_angle());
    let (ahead, astern) = (along(&lead), along(&tail));
    let head = lead.middle();
    match shot {
        // A coach has no windscreen, so in front of it.
        Shot::Cab => {
            let car = leading_car(train);
            let eye = head + ahead * (car.vehicle.length / 2.0 + 0.2);
            look((eye, 3.4), (eye + ahead * 60.0, 1.6), 62.0)
        }
        Shot::Chase => {
            let middle = tail.middle();
            let from = middle - astern * 30.0 + right(astern) * 5.0;
            look((from, 10.0), (middle + astern * 22.0, 1.5), 50.0)
        }
        Shot::Side => {
            let from = head + right(ahead) * 15.0 + ahead * 9.0;
            look((from, 2.6), (head - ahead * 1.5, 2.6), 52.0)
        }
        Shot::Drone => {
            let centre = (lead.middle() + tail.middle()) / 2.0;
            let radius = f32::max(34.0, train.length() * 0.8);
            look((centre + Vec2::from_angle(reel.angle) * radius, radius * 0.5), (centre, 2.0), 45.0)
        }
        Shot::Trackside | Shot::Cut => {
            let is_near = |(spot, reach): &(Vec3, f32)| spot.xz().distance(head) <= reach + 60.0;
            let (spot, _) = *match reel.spot.take_if(|spot| is_near(spot)) {
                Some(same) => reel.spot.insert(same),
                None => reel.spot.insert(choose_spot(fleet, train)),
            };
            // Zooms in on a train far away.
            let wide = (2.0 * (8.0 / spot.xz().distance(head)).atan()).to_degrees().clamp(12.0, 60.0);
            look((spot.xz(), spot.y), (head + ahead * 2.0, 2.6), wide)
        }
    }
}

/// From a place at a height to another one.
fn look(from: (Vec2, f32), at: (Vec2, f32), fov: f32) -> Aim {
    (Transform::from_translation(to_world(from.0, from.1)).looking_at(to_world(at.0, at.1), Vec3::Y), fov)
}

/// Picks a place beside the track where the train will soon pass, clear of other tracks and hills,
/// and tells how far ahead that is.
fn choose_spot(fleet: &Fleet, train: &Train) -> (Vec3, f32) {
    let reach = (train.speed() * 6.0).clamp(40.0, 170.0);
    let (point, heading) = fleet.place_ahead(train, reach);
    let network = fleet.network();
    let places = SIDESTEPS.map(|step| point + right_of(heading) * step);
    let is_clear = |place: &Vec2| {
        network.find(*place, 4.0).is_none() && !network.obstacles().iter().any(|hill| hill.contains(*place))
    };
    let spot = places.into_iter().find(is_clear).unwrap_or(places[0]);
    (to_world(spot, 1.9 + ground_height_at(network, spot)), reach)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_shot_goes_through_the_others() {
        let mut film = Film::default();
        film.start(3);
        let mut seen = Vec::new();
        for _ in 0..50 {
            let reel = film.0.as_mut().unwrap();
            if seen.last() != Some(&reel.current_shot()) {
                seen.push(reel.current_shot());
            }
            reel.pass(1.0);
        }
        assert_eq!(seen, [Shot::Trackside, Shot::Chase, Shot::Side, Shot::Cab, Shot::Drone, Shot::Trackside]);
        assert_eq!((film.shot(), film.train()), (Some(Shot::Cut), Some(3)));
    }

    #[test]
    fn a_chosen_shot_stays() {
        let mut film = Film::default();
        film.show(Shot::Side);
        assert!(!film.is_on());
        film.start(1);
        film.show(Shot::Side);
        let reel = film.0.as_mut().unwrap();
        for _ in 0..100 {
            reel.pass(1.0);
        }
        assert_eq!(reel.current_shot(), Shot::Side);
        film.stop();
        assert!(!film.is_on() && film.seat().is_none());
    }
}
