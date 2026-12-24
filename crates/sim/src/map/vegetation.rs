use crate::math::{Rect, Vec2, floor_to_int, lerp, round_to_int};
use crate::stations::{Crosswalk, Platform, StationBuilding};
use crate::tile_grid::TileGrid;
use crate::tracks::{TrackCurve, TrackNetwork};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlantKind {
    Spruce,
    Oak,
    Birch,
    Bush,
    Grass,
}

impl PlantKind {
    /// The lowest and the tallest of a kind, in metres.
    pub fn sizes(self) -> (f32, f32) {
        match self {
            Self::Spruce => (8.0, 15.0),
            Self::Oak => (6.5, 11.0),
            Self::Birch => (7.0, 11.0),
            Self::Bush => (1.1, 2.4),
            Self::Grass => (0.28, 0.7),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Spruce => "Smrk",
            Self::Oak => "Dub",
            Self::Birch => "Bříza",
            Self::Bush => "Keř",
            Self::Grass => "Tráva",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Plant {
    pub kind: PlantKind,
    pub place: Vec2,
    /// Its height in metres.
    pub size: f32,
    /// In radians.
    pub turn: f32,
    /// From 0 for the darkest to 1 for the lightest of its kind.
    pub tone: f32,
}

impl Plant {
    /// How far its leaves reach from its middle, in metres.
    pub fn crown(&self) -> f32 {
        self.size
            * match self.kind {
                PlantKind::Spruce | PlantKind::Birch => 0.21,
                PlantKind::Oak => 0.37,
                PlantKind::Bush | PlantKind::Grass => 0.7,
            }
    }
}

// Only so that they can be kept in sorted sets.
impl Ord for Plant {
    fn cmp(&self, other: &Self) -> Ordering {
        let numbers = |p: &Self| [p.place.x, p.place.y, p.size, p.turn, p.tone];
        let pairs = numbers(self).into_iter().zip(numbers(other));
        pairs.fold(self.kind.cmp(&other.kind), |order, (a, b)| order.then(a.total_cmp(&b)))
    }
}

impl PartialOrd for Plant {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Plant {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Plant {}

/// A square of the ground, by its number to the east and south from the middle of the map.
pub type Cell = (i32, i32);

/// Metres along the side of a square whose trees are drawn together, and of one with grass.
pub const WOOD_SQUARE: f32 = 256.0;
pub const GRASS_SQUARE: f32 = 32.0;

// At most one tree or bush grows by itself in every cell this wide.
const TREE_STEP: f32 = 8.0;
const GRASS_STEP: f32 = 2.6;
// Metres across which woods and meadows change.
const WOOD_SCALE: f32 = 210.0;
// Of the noise from 0 to 1: where woods begin, and where they are dense.
const WOOD_FROM: f32 = 0.60;
const WOOD_FULL: f32 = 0.74;

pub fn square_at(point: Vec2, side: f32) -> Cell {
    (floor_to_int(point.x / side), floor_to_int(point.y / side))
}

/// The cell something that grew by itself belongs to, which tells it from all others.
pub fn cell_of(place: Vec2) -> Cell {
    square_at(place, TREE_STEP)
}

/// The square of trees that such a cell lies in.
pub fn square_of(cell: Cell) -> Cell {
    square_at((corner_of(cell) + 0.5) * TREE_STEP, WOOD_SQUARE)
}

fn corner_of(cell: Cell) -> Vec2 {
    Vec2::new(cell.0 as f32, cell.1 as f32)
}

/// A number from 0 to 1 that is always the same for the same cell.
pub fn chance(cell: Cell, what: i32, seed: i32) -> f32 {
    let mixed = (cell.0 as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((cell.1 as u32).wrapping_mul(668_265_263))
        .wrapping_add((what as u32).wrapping_mul(2_246_822_519))
        .wrapping_add((seed as u32).wrapping_mul(3_266_489_917));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    let mixed = (mixed ^ (mixed >> 16)).wrapping_mul(2_654_435_761);
    ((mixed ^ (mixed >> 15)) & 0xff_ffff) as f32 / 0x100_0000 as f32
}

/// Rises from 0 to 1 between two values, slowly at both ends.
fn smooth_step(from: f32, to: f32, value: f32) -> f32 {
    let x = ((value - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where plants grow by themselves: woods, single trees, bushes and grass. Always the same ones for
/// a map's seed; what is built only takes some of them away.
#[derive(Clone, Copy, Debug)]
pub struct Vegetation {
    pub seed: i32,
}

impl Vegetation {
    /// The trees and bushes of a square, given by its number from the middle of the map.
    pub fn trees_in(&self, square: Cell) -> Vec<Plant> {
        let mut plants = Vec::new();
        let count = round_to_int(WOOD_SQUARE / TREE_STEP);
        let limit = TileGrid::HALF_WORLD_SIZE - 2.0;
        for y in 0..count {
            for x in 0..count {
                let cell = (square.0 * count + x, square.1 * count + y);
                let aside = Vec2::new(0.1 + 0.8 * self.chance(cell, 1), 0.1 + 0.8 * self.chance(cell, 2));
                let place = (corner_of(cell) + aside) * TREE_STEP;
                if place.abs().max_element() <= limit {
                    plants.extend(self.tree_at(cell, place));
                }
            }
        }
        plants
    }

    fn tree_at(&self, cell: Cell, place: Vec2) -> Option<Plant> {
        let noise = self.noise(place / WOOD_SCALE, 10) * 0.75 + self.noise(place / WOOD_SCALE * 3.1, 11) * 0.25;
        let wood = smooth_step(WOOD_FROM, WOOD_FULL, noise);
        let luck = self.chance(cell, 3);
        let grown = |kind: PlantKind, smaller: f32| {
            let (least, most) = kind.sizes();
            Plant {
                kind,
                place,
                size: lerp(least, most, self.chance(cell, 4)) - smaller,
                turn: self.chance(cell, 5) * TAU,
                tone: self.chance(cell, 6),
            }
        };
        if luck < wood * 0.8 {
            let is_spruce = self.noise(place / 330.0, 12) + (self.chance(cell, 7) - 0.5) * 0.35 > 0.5;
            Some(if is_spruce {
                grown(PlantKind::Spruce, 0.0)
            } else if self.chance(cell, 8) < 0.2 {
                grown(PlantKind::Birch, 0.0)
            } else {
                grown(PlantKind::Oak, 0.0)
            })
        } else if luck > 1.0 - 0.018 - 0.35 * wood * (1.0 - wood) {
            // Bushes grow thickest along the edges of woods.
            Some(grown(PlantKind::Bush, 0.0))
        } else if luck > 0.955 && luck < 0.965 {
            Some(grown(if self.chance(cell, 8) < 0.3 { PlantKind::Birch } else { PlantKind::Oak }, 1.0))
        } else {
            None
        }
    }

    pub fn grass_in(&self, square: Cell) -> Vec<Plant> {
        let mut plants = Vec::new();
        let count = round_to_int(GRASS_SQUARE / GRASS_STEP);
        for y in 0..count {
            for x in 0..count {
                let cell = (square.0 * count + x, square.1 * count + y);
                let aside = Vec2::new(self.chance(cell, 21), self.chance(cell, 22));
                let place = (corner_of(cell) + aside) * (GRASS_SQUARE / count as f32);
                // In patches, with open grass between them.
                if self.chance(cell, 23) > smooth_step(0.25, 0.8, self.noise(place / 17.0, 24)) {
                    continue;
                }
                plants.push(Plant {
                    kind: PlantKind::Grass,
                    place,
                    size: 0.28 + 0.42 * self.chance(cell, 25),
                    turn: self.chance(cell, 26) * TAU,
                    tone: self.chance(cell, 27),
                });
            }
        }
        plants
    }

    fn chance(&self, cell: Cell, what: i32) -> f32 {
        chance(cell, what, self.seed)
    }

    fn noise(&self, point: Vec2, what: i32) -> f32 {
        let (x, y) = square_at(point, 1.0);
        let (across, down) = (smooth_step(0.0, 1.0, point.x - x as f32), smooth_step(0.0, 1.0, point.y - y as f32));
        let row = |y: i32| lerp(self.chance((x, y), what), self.chance((x + 1, y), what), across);
        lerp(row(y), row(y + 1), down)
    }
}

// From the centre of a track: bushes, and how much further trees stay for every metre of
// their height. That way they never hide a track from the camera above.
const BUSH_FROM_TRACK: f32 = 6.5;
const FURTHER_BY_HEIGHT: f32 = 1.25;
const GRASS_FROM_TRACK: f32 = 3.4;
const MOST_REACH: f32 = 26.0;
// Planted ones may stand as near as their leaves allow, this far from the centre of a track.
const PLANTED_FROM_TRACK: f32 = 2.6;

/// What is built in and around a square, where some plants have to go.
pub struct Clearing<'a> {
    tracks: Vec<&'a TrackCurve>,
    platforms: Vec<&'a Platform>,
    buildings: Vec<&'a StationBuilding>,
    crosswalks: Vec<&'a Crosswalk>,
    hills: Vec<Rect>,
}

/// How far a plant stays from things, in metres.
struct Distances {
    track: f32,
    platform: f32,
    building: f32,
    crosswalk: f32,
    hill: f32,
}

impl<'a> Clearing<'a> {
    pub fn in_square(network: &'a TrackNetwork, square: Cell, side: f32) -> Self {
        Self::around(network, (corner_of(square) + 0.5) * side, side * 0.71)
    }

    /// What is built in and around a circle.
    pub fn around(network: &'a TrackNetwork, middle: Vec2, radius: f32) -> Self {
        let reach = radius + MOST_REACH;
        let area = Rect { position: middle, size: Vec2::ZERO }.grow(reach);
        Self {
            tracks: network.segments().values().map(|s| &s.curve).filter(|c| c.may_be_within(middle, reach)).collect(),
            platforms: network
                .platforms()
                .values()
                .filter(|p| p.path().iter().any(|c| c.may_be_within(middle, reach)))
                .collect(),
            buildings: network
                .buildings()
                .values()
                .filter(|b| b.place.distance(middle) < reach + b.size().length())
                .collect(),
            crosswalks: network
                .crosswalks()
                .values()
                .filter(|c| c.from.distance(middle) < reach + c.length())
                .collect(),
            hills: network.obstacles().iter().copied().filter(|o| o.intersects(&area)).collect(),
        }
    }

    /// Whether a plant that grows by itself has room here.
    pub fn is_free(&self, plant: &Plant) -> bool {
        // Crowns are about half as wide as trees are tall.
        let beside = 1.5 + plant.size * 0.35;
        self.is_clear(
            plant.place,
            &match plant.kind {
                PlantKind::Grass => {
                    Distances { track: GRASS_FROM_TRACK, platform: 0.4 + 0.6, building: 0.4, crosswalk: 0.4, hill: 0.0 }
                }
                kind => Distances {
                    track: BUSH_FROM_TRACK + if kind == PlantKind::Bush { 0.0 } else { plant.size * FURTHER_BY_HEIGHT },
                    platform: beside + 0.6,
                    building: beside + 1.5,
                    crosswalk: beside,
                    hill: beside,
                },
            },
        )
    }

    /// The player wants it there, so it only has to go where it would touch something.
    pub fn is_free_for_planted(&self, plant: &Plant) -> bool {
        let crown = plant.crown();
        // Leaves of trees hang over platforms and paths.
        let beside = if plant.kind == PlantKind::Bush { crown } else { 0.6 };
        plant.place.abs().max_element() <= TileGrid::HALF_WORLD_SIZE - 2.0
            && self.is_clear(
                plant.place,
                &Distances {
                    track: PLANTED_FROM_TRACK + crown,
                    platform: beside,
                    building: crown,
                    crosswalk: beside,
                    hill: if plant.kind == PlantKind::Grass { 0.0 } else { beside },
                },
            )
    }

    fn is_clear(&self, place: Vec2, from: &Distances) -> bool {
        !self.tracks.iter().any(|t| t.may_be_within(place, from.track) && t.distance_to(place) < from.track)
            && !self.hills.iter().any(|h| h.grow(from.hill).contains(place))
            && !self.platforms.iter().any(|p| p.locate(place, from.platform).is_some())
            && !self.buildings.iter().any(|b| b.contains(place, from.building))
            && !self.crosswalks.iter().any(|c| c.contains(place, from.crosswalk))
    }
}
