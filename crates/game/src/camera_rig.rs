//! An orthographic camera that looks down at a point on the ground.
//! WASD pans, the scroll wheel zooms, Q and E turn the view by 90 degrees.

use crate::film::Film;
use crate::keys::Action;
use crate::mouse::Mouse;
use crate::settings::Settings;
use crate::ui::Interface;
use bevy::camera::{Exposure, ScalingMode};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::view::{DebandDither, Tonemapping};
use bevy::window::RequestRedraw;
use bevy_egui::input::EguiWantsInput;
use glam::Affine3A;
use sim::map::Map;
use sim::math::lerp;
use sim::saves::SavedView;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

pub const TILT_DEGREES: f32 = 30.0;
pub const MIN_SIZE: f32 = 20.0;
pub const MAX_SIZE: f32 = 1000.0;

/// Far enough back that the near plane never cuts the ground at `MAX_SIZE`.
const DISTANCE: f32 = 1600.0;
const DEFAULT_SIZE: f32 = 90.0;
const ZOOM_STEP: f32 = 1.15;
/// Screen heights panned per second.
const PAN_SPEED: f32 = 0.8;
const SMOOTHING: f32 = 12.0;
/// Too small to see, as a share of the view.
const SETTLED: f32 = 0.0002;
/// Touchpads tell how far fingers moved, which counts as one step of a wheel.
const PIXELS_PER_STEP: f32 = 40.0;
/// While nothing moves, no frames are drawn. The first one after that must not make up for the whole pause.
const FIRST_FRAME: f32 = 1.0 / 60.0;

/// The view eases towards where it is heading.
#[derive(Component, Debug)]
pub struct CameraRig {
    focus: Vec2,
    size: f32,
    yaw: f32,
    target_focus: Vec2,
    target_size: f32,
    target_yaw: f32,
    is_settled: bool,
    /// Metres from the middle of the map to its edges, where it stops.
    limit: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            focus: Vec2::ZERO,
            size: DEFAULT_SIZE,
            yaw: FRAC_PI_4,
            target_focus: Vec2::ZERO,
            target_size: DEFAULT_SIZE,
            target_yaw: FRAC_PI_4,
            is_settled: false,
            limit: Map::default().half_size(),
        }
    }
}

impl CameraRig {
    /// The ground in the middle of the view.
    pub fn focus(&self) -> Vec2 {
        self.focus
    }

    /// Metres of view height.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// What is to the right on the screen.
    pub fn right(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::X
    }

    /// Where the view is heading.
    pub fn target_focus(&self) -> Vec2 {
        self.target_focus
    }

    pub fn target_size(&self) -> f32 {
        self.target_size
    }

    /// Pans in screen directions: +X is right, +Y is down.
    pub fn pan(&mut self, direction: Vec2, seconds: f32) {
        // The tilt squashes depth on screen, so cover more ground to match sideways speed.
        let depth_scale = 1.0 / TILT_DEGREES.to_radians().sin();
        let ground = Vec2::from_angle(-self.target_yaw).rotate(direction * Vec2::new(1.0, depth_scale));
        let limit = Vec2::splat(self.limit);
        self.target_focus = (self.target_focus + ground * self.target_size * PAN_SPEED * seconds).clamp(-limit, limit);
    }

    /// Shows another map, from the place where a player was looking or from its middle.
    pub fn enter(&mut self, map: &Map, view: Option<SavedView>) {
        self.limit = map.half_size();
        let view = view.unwrap_or(SavedView { focus: Vec2::ZERO, size: DEFAULT_SIZE });
        self.jump_to(view.focus, Some(view.size));
    }

    /// Positive steps zoom out.
    pub fn zoom_by(&mut self, steps: i32) {
        self.target_size = (self.target_size * ZOOM_STEP.powi(steps)).clamp(MIN_SIZE, MAX_SIZE);
    }

    pub fn rotate_quarter(&mut self, quarters: i32) {
        self.target_yaw += quarters as f32 * FRAC_PI_2;
    }

    /// Metres from the middle of the map to its edges.
    pub fn limit(&self) -> f32 {
        self.limit
    }

    /// Looks at another place at once, without panning there. Without a size it keeps the one it has.
    pub fn jump_to(&mut self, focus: Vec2, size: Option<f32>) {
        // What lies off the map cannot be seen.
        let focus = focus.clamp(Vec2::splat(-self.limit), Vec2::splat(self.limit));
        (self.focus, self.target_focus) = (focus, focus);
        if let Some(size) = size {
            self.target_size = size.clamp(MIN_SIZE, MAX_SIZE);
            self.size = self.target_size;
        }
        self.is_settled = false;
    }

    /// Goes a little nearer to where it is heading. False if it had been there already.
    fn ease(&mut self, seconds: f32) -> bool {
        let nothing = self.target_size * SETTLED;
        let is_moving = self.focus.distance(self.target_focus) > nothing
            || (self.yaw - self.target_yaw).abs() > SETTLED
            || (self.size - self.target_size).abs() > nothing;
        if !is_moving && self.is_settled {
            return false;
        }
        let seconds = if self.is_settled { seconds.min(FIRST_FRAME) } else { seconds };
        self.is_settled = !is_moving;
        let weight = if is_moving { 1.0 - (-SMOOTHING * seconds).exp() } else { 1.0 };
        self.focus = self.focus.lerp(self.target_focus, weight);
        self.yaw = lerp(self.yaw, self.target_yaw, weight);
        self.size = lerp(self.size, self.target_size, weight);
        true
    }

    fn transform(&self) -> Transform {
        let rotation = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(-TILT_DEGREES.to_radians());
        let focus = Vec3::new(self.focus.x, 0.0, self.focus.y);
        Transform::from_translation(focus + rotation * Vec3::Z * DISTANCE).with_rotation(rotation)
    }

    /// What is seen where on a screen of this size.
    pub fn sight(&self, screen: Vec2) -> Sight {
        Sight { camera: self.transform().compute_affine(), size: self.size, screen }
    }

    fn projection(&self) -> Projection {
        Projection::Orthographic(OrthographicProjection {
            near: 1.0,
            far: DISTANCE * 2.5,
            scaling_mode: ScalingMode::FixedVertical { viewport_height: self.size },
            ..OrthographicProjection::default_3d()
        })
    }
}

/// Turns places on the screen, in pixels of the interface, into places on the map and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    camera: Affine3A,
    size: f32,
    screen: Vec2,
}

impl Sight {
    pub fn metres_per_pixel(&self) -> f32 {
        self.size / self.screen.y
    }

    /// The ground that is seen there.
    pub fn ground_at(&self, pixel: Vec2) -> Vec2 {
        let from_middle = (pixel - self.screen / 2.0) * self.metres_per_pixel();
        let from = self.camera.transform_point3(Vec3::new(from_middle.x, -from_middle.y, 0.0));
        let ahead = self.camera.transform_vector3(Vec3::NEG_Z);
        let hit = from - ahead * (from.y / ahead.y);
        Vec2::new(hit.x, hit.z)
    }

    /// Where a place in the world is seen.
    pub fn pixel_of(&self, place: Vec3) -> Vec2 {
        let seen = self.camera.inverse().transform_point3(place);
        self.screen / 2.0 + Vec2::new(seen.x, -seen.y) / self.metres_per_pixel()
    }

    /// Metres from the camera, measured the way it looks.
    pub fn depth_of(&self, place: Vec3) -> f32 {
        -self.camera.inverse().transform_point3(place).z
    }
}

/// From a point to the nearest one between two others.
pub fn distance_to_line(point: Vec2, from: Vec2, to: Vec2) -> f32 {
    let along = to - from;
    let part = if along == Vec2::ZERO { 0.0 } else { (point - from).dot(along) / along.length_squared() };
    point.distance(from + along * part.clamp(0.0, 1.0))
}

pub struct CameraRigPlugin;

impl Plugin for CameraRigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, spawn).add_systems(Update, (steer, follow).chain().in_set(CameraRigSystems));
    }
}

/// Whatever moves the view.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CameraRigSystems;

/// Makes a light of strength 1 show a white wall that faces it as white.
pub fn plain_exposure() -> Exposure {
    Exposure { ev100: -1.2f32.log2() }
}

fn spawn(mut commands: Commands) {
    let rig = CameraRig::default();
    commands.spawn((
        Name::new("Camera"),
        Camera3d::default(),
        rig.transform(),
        rig.projection(),
        rig,
        Msaa::Sample4,
        Tonemapping::None,
        DebandDither::Disabled,
        plain_exposure(),
    ));
}

fn steer(
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    time: Res<Time<Real>>,
    (mouse, interface, film, windows): (Res<Mouse>, Res<EguiWantsInput>, Res<Film>, Res<Interface>),
    settings: Res<Settings>,
    mut rig: Single<&mut CameraRig>,
    mut scrolled: Local<f32>,
    mut was_panning: Local<bool>,
) {
    if film.is_on() || windows.menu.is_some() {
        wheel.clear();
        return;
    }
    let is_writing = interface.wants_keyboard_input();
    let hold = |action| f32::from(settings.keys.is_held(action, &keys));
    let axis = |negative, positive| hold(positive) - hold(negative);
    let direction = Vec2::new(axis(Action::MoveLeft, Action::MoveRight), axis(Action::MoveUp, Action::MoveDown));
    let is_panning = direction != Vec2::ZERO && !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let is_panning = is_panning && !is_writing;
    if is_panning {
        let seconds = if *was_panning { time.delta_secs() } else { time.delta_secs().min(FIRST_FRAME) };
        rig.pan(direction.clamp_length_max(1.0), seconds);
    }
    *was_panning = is_panning;

    if mouse.on_map().is_none() {
        // It scrolls lists there.
        wheel.clear();
    }
    for turn in wheel.read() {
        *scrolled -= match turn.unit {
            MouseScrollUnit::Line => turn.y,
            MouseScrollUnit::Pixel => turn.y / PIXELS_PER_STEP,
        };
    }
    if scrolled.abs() >= 1.0 {
        rig.zoom_by(scrolled.trunc() as i32);
        *scrolled = scrolled.fract();
    }

    if is_writing {
        return;
    }
    if settings.keys.is_tapped(Action::TurnLeft, &keys) {
        rig.rotate_quarter(-1);
    }
    if settings.keys.is_tapped(Action::TurnRight, &keys) {
        rig.rotate_quarter(1);
    }
}

fn follow(
    time: Res<Time<Real>>,
    film: Res<Film>,
    mut was_filming: Local<bool>,
    rig: Single<(&mut CameraRig, &mut Transform, &mut Projection)>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let (mut rig, mut transform, mut projection) = rig.into_inner();
    if film.is_on() {
        *was_filming = true;
        return;
    }
    if std::mem::take(&mut *was_filming) {
        // The camera has been elsewhere.
        rig.is_settled = false;
    }
    if rig.ease(time.delta_secs()) {
        *transform = rig.transform();
        *projection = rig.projection();
        redraw.write(RequestRedraw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_eases_towards_the_target_and_stops() {
        let mut rig = CameraRig::default();
        rig.pan(Vec2::X, 1.0);
        rig.zoom_by(3);
        rig.rotate_quarter(1);
        let mut frames = 0;
        while rig.ease(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 120, "still moving after two seconds");
        }
        assert!(frames > 20, "it only took {frames} frames");
        assert_eq!((rig.focus, rig.size, rig.yaw), (rig.target_focus, rig.target_size, rig.target_yaw));
    }

    #[test]
    fn a_long_pause_does_not_make_it_jump() {
        let mut rig = CameraRig::default();
        while rig.ease(1.0 / 60.0) {}
        rig.zoom_by(5);
        rig.ease(30.0);
        assert!(rig.size < lerp(DEFAULT_SIZE, rig.target_size, 0.25), "{}", rig.size);
    }

    #[test]
    fn panning_follows_the_screen() {
        for quarters in 0..4 {
            let mut rig = CameraRig::default();
            rig.rotate_quarter(quarters);
            while rig.ease(1.0 / 60.0) {}
            let transform = rig.transform();
            for (direction, on_screen) in [(Vec2::X, transform.right()), (Vec2::NEG_Y, transform.up())] {
                let before = rig.target_focus;
                rig.pan(direction, 0.1);
                let moved = rig.target_focus - before;
                let moved = Vec3::new(moved.x, 0.0, moved.y);
                // As far on screen whichever way it goes.
                assert!(
                    (moved.dot(*on_screen) - DEFAULT_SIZE * PAN_SPEED * 0.1).abs() < 1e-2,
                    "{quarters} {direction}"
                );
            }
        }
    }

    #[test]
    fn the_mouse_finds_what_is_seen_under_it() {
        let mut rig = CameraRig::default();
        rig.jump_to(Vec2::new(120.0, -45.0), Some(200.0));
        let sight = rig.sight(Vec2::new(1000.0, 500.0));
        assert!(sight.ground_at(Vec2::new(500.0, 250.0)).distance(rig.focus) < 0.05);
        for pixel in [Vec2::new(10.0, 20.0), Vec2::new(900.0, 480.0)] {
            let ground = sight.ground_at(pixel);
            assert!(sight.pixel_of(Vec3::new(ground.x, 0.0, ground.y)).distance(pixel) < 0.1, "{ground}");
        }
        // What is further up on the screen is further away.
        let depth = |pixel| {
            let ground = sight.ground_at(pixel);
            sight.depth_of(Vec3::new(ground.x, 0.0, ground.y))
        };
        assert!(depth(Vec2::new(500.0, 100.0)) > depth(Vec2::new(500.0, 400.0)));
    }

    #[test]
    fn it_stays_on_the_map() {
        let mut rig = CameraRig::default();
        rig.pan(Vec2::ONE, 1000.0);
        assert!(rig.target_focus.abs().max_element() <= rig.limit);
        rig.zoom_by(100);
        assert_eq!(rig.target_size, MAX_SIZE);
        rig.zoom_by(-100);
        assert_eq!(rig.target_size, MIN_SIZE);
    }
}
