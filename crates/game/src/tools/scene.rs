//! What a tool can see: where the mouse is, and what stands there.

use super::glow::Glow;
use crate::camera_rig::Sight;
use crate::landscape::Plants;
use crate::signals::{ElectricSigns, LimitSigns, SignalLook};
use crate::tracks::Overheads;
use bevy::ecs::resource::Resource;
use glam::{Affine3A, Vec2};
use sim::map::Plant;
use sim::stations::StationBuilding;
use sim::tracks::TrackCurve;
use sim::trains::{Stance, Vehicle};

/// How near the mouse has to be to track.
pub const PICK_METRES: f32 = 3.0;
/// Metres around a train that still count as the train.
pub const TRAIN_PICK: f32 = 0.5;
const PICK_PIXELS: f32 = 14.0;

/// Everything besides the railway that decides what a click does.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub overheads: &'a Overheads,
    pub plants: &'a Plants,
    pub signs: &'a ElectricSigns,
    pub limits: &'a LimitSigns,
    pub sight: Sight,
    /// Metres from the middle of the map to its edges.
    pub limit: f32,
    /// In pixels of the interface.
    pub mouse: Vec2,
    pub is_ctrl: bool,
    pub is_shift: bool,
}

impl Scene<'_> {
    /// What the mouse points at. Where there is no map, that is its edge.
    pub fn ground(&self) -> Vec2 {
        self.sight.ground_at(self.mouse).clamp(Vec2::splat(-self.limit), Vec2::splat(self.limit))
    }

    /// Things are easier to hit when zoomed out.
    pub fn pick_range(&self) -> f32 {
        PICK_METRES.max(PICK_PIXELS * self.sight.metres_per_pixel())
    }
}

/// Something marked on the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Ribbon {
        curves: Vec<TrackCurve>,
        glow: Glow,
        width: f32,
        height: f32,
    },
    /// A flat disc: its middle on the ground and its height.
    Disc(Vec2, f32),
    Ring {
        centre: Vec2,
        radius: f32,
        width: f32,
        glow: Glow,
    },
    /// Around a mast.
    Post(Vec2, Glow),
}

/// Something that would be put up by a click.
#[derive(Clone, Debug, PartialEq)]
pub enum Ghost {
    /// Vehicles, where they would stand, and whether their pantographs would be up.
    Train(Vec<(Vehicle, Stance, bool)>),
    Signal(SignalLook, Affine3A),
    /// The height of its floor, and the name on it.
    Building(StationBuilding, f32, String),
    Plants(Vec<Plant>),
}

/// What a click would do.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub marks: Vec<Mark>,
    pub ghost: Option<Ghost>,
    /// Further points for a train, with their numbers.
    pub points: Vec<(usize, Vec2)>,
}

impl Preview {
    /// Marks track.
    pub fn highlight(&mut self, curve: TrackCurve, glow: Glow) {
        self.ribbon(vec![curve], glow, 3.0, 0.6);
    }

    pub fn ribbon(&mut self, curves: Vec<TrackCurve>, glow: Glow, width: f32, height: f32) {
        if !curves.is_empty() {
            self.marks.push(Mark::Ribbon { curves, glow, width, height });
        }
    }

    pub fn circle(&mut self, scene: &Scene, centre: Vec2, radius: f32, is_good: bool) {
        // Three pixels wide from any distance.
        let width = 3.0 * scene.sight.metres_per_pixel();
        self.marks.push(Mark::Ring { centre, radius, width, glow: Glow::of(is_good) });
    }
}
