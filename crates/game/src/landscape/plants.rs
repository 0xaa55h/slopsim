//! Shows trees and bushes everywhere, but grass only near the camera. Does nothing while neither
//! the camera moves nor anything is built.

use super::plant_models::{detailed, place_of, simple};
use crate::camera_rig::{CameraRig, Sight, distance_to_line};
use crate::film::Film;
use crate::model::{Crowd, Part, Seen};
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use crate::tracks::to_world;
use bevy::prelude::*;
use glam::Vec2;
use imbl::ordmap::DiffItem;
use imbl::{OrdMap, OrdSet};
use sim::map::{
    Cell, Clearing, GRASS_SQUARE, Plant, PlantKind, Vegetation, WOOD_SQUARE, cell_of, square_at, square_of,
};
use sim::math::{Rect, ceil_to_int};
use sim::stations::{Crosswalk, Platform, StationBuilding};
use sim::tile_grid::TileGrid;
use sim::tracks::{TrackCurve, TrackNetwork, TrackSegment};
use std::collections::{BTreeMap, BTreeSet};

/// The camera shows grass up to this many metres of view height; from higher it could not be seen.
const GRASS_UP_TO: f32 = 130.0;
/// How far the camera moves before other grass is shown.
const GRASS_MOVES: f32 = 8.0;
/// From further away trees are drawn in their simplest form.
const DETAILED_WITHIN: f32 = 275.0;
/// The same in a film, by the distance of the wood, and up to where bushes are seen at all.
const DETAILED_IN_FILM: f32 = 60.0;
const BUSHES_IN_FILM: f32 = 500.0;
/// Metres of grass around the camera of a film.
const GRASS_IN_FILM: f32 = 110.0;
/// Metres around something built within which plants may have to go.
const REACH: f32 = 27.0;

/// Metres from what the mouse points at to the foot of the tallest tree seen there, and the pixels in which any is hit.
const TALLEST_SEEN: f32 = 32.0;
const LEAST_PICK: f32 = 6.0;

const TREES: [PlantKind; 4] = [PlantKind::Spruce, PlantKind::Oak, PlantKind::Birch, PlantKind::Bush];

/// All trees and bushes that stand now, and the grass near the camera.
#[derive(Resource, Default)]
pub struct Plants {
    built_for: Option<Version>,
    seed: Option<i32>,
    /// What grows by itself in every square, before anything is cleared.
    grown: BTreeMap<Cell, Vec<Plant>>,
    woods: BTreeMap<Cell, Wood>,
    cleared: ClearedFor,
    grass: BTreeMap<Cell, Entity>,
    /// Where grass was shown last, and how far around.
    grass_around: Option<(Vec2, f32)>,
}

/// The trees and bushes of a square.
struct Wood {
    plants: Vec<Plant>,
    model: Option<Entity>,
}

/// Everything that plants have to go for, as it was when they were cleared.
#[derive(Clone, Default)]
struct ClearedFor {
    segments: OrdMap<i32, TrackSegment>,
    platforms: OrdMap<i32, Platform>,
    buildings: OrdMap<i32, StationBuilding>,
    crosswalks: OrdMap<i32, Crosswalk>,
    planted: OrdSet<Plant>,
    felled: OrdSet<Cell>,
}

impl ClearedFor {
    fn of(network: &TrackNetwork) -> Self {
        Self {
            segments: network.segments().clone(),
            platforms: network.platforms().clone(),
            buildings: network.buildings().clone(),
            crosswalks: network.crosswalks().clone(),
            planted: network.planted().clone(),
            felled: network.felled().clone(),
        }
    }

    /// Where plants may have to go or can grow back since then.
    fn areas_changed(&self, now: &Self) -> Vec<Rect> {
        let mut areas = Vec::new();
        compare(&mut areas, &self.segments, &now.segments, |s| along(&s.curve));
        compare(&mut areas, &self.platforms, &now.platforms, |p| p.path().iter().flat_map(along).collect());
        compare(&mut areas, &self.buildings, &now.buildings, |b| b.points(20.0));
        compare(&mut areas, &self.crosswalks, &now.crosswalks, |c| vec![c.from, c.to]);
        areas
    }

    /// The squares of trees where something was planted or felled since then.
    fn squares_changed(&self, now: &Self) -> BTreeSet<Cell> {
        let planted = self.planted.clone().symmetric_difference(now.planted.clone());
        let felled = self.felled.clone().symmetric_difference(now.felled.clone());
        planted.iter().map(|p| square_at(p.place, WOOD_SQUARE)).chain(felled.iter().copied().map(square_of)).collect()
    }
}

/// Adds the areas around everything that is not the same any more, given by its outline.
fn compare<T: Clone + PartialEq>(
    areas: &mut Vec<Rect>,
    before: &OrdMap<i32, T>,
    now: &OrdMap<i32, T>,
    outline: impl Fn(&T) -> Vec<Vec2>,
) {
    let mut add = |thing: &T| {
        let points = outline(thing);
        // In pieces, as the box around a long slanting track is mostly empty.
        for (i, point) in points.iter().enumerate() {
            let last = points[i.saturating_sub(1)];
            areas.push(Rect { position: last, size: Vec2::ZERO }.expand(*point).grow(REACH));
        }
    };
    for change in before.diff(now) {
        match change {
            DiffItem::Add(_, thing) | DiffItem::Remove(_, thing) => add(thing),
            DiffItem::Update { old: (_, old), new: (_, new) } => {
                add(old);
                add(new);
            }
        }
    }
}

fn along(curve: &TrackCurve) -> Vec<Vec2> {
    let steps = ceil_to_int(curve.length / 60.0).max(1);
    (0..=steps).map(|i| curve.point_at(curve.length * i as f32 / steps as f32)).collect()
}

fn squares_under(areas: &[Rect], side: f32) -> BTreeSet<Cell> {
    let mut squares = BTreeSet::new();
    for area in areas {
        let (from, to) = (square_at(area.position, side), square_at(area.position + area.size, side));
        squares.extend((from.1..=to.1).flat_map(|y| (from.0..=to.0).map(move |x| (x, y))));
    }
    squares
}

impl Plants {
    /// How many trees and bushes stand on the map.
    pub fn tree_count(&self) -> usize {
        self.woods.values().map(|wood| wood.plants.len()).sum()
    }

    /// All trees and bushes that stand in a circle.
    pub fn within(&self, centre: Vec2, radius: f32) -> Vec<Plant> {
        let around = Rect { position: centre, size: Vec2::ZERO }.grow(radius);
        let squares = squares_under(&[around], WOOD_SQUARE);
        let plants = squares.iter().filter_map(|square| self.woods.get(square)).flat_map(|wood| &wood.plants);
        plants.filter(|plant| plant.place.distance(centre) <= radius).copied().collect()
    }

    /// The tree or bush that is seen at a point of the screen. What counts is its leaves, not where
    /// it stands.
    pub fn find_under(&self, sight: &Sight, mouse: Vec2) -> Option<Plant> {
        let mut found = None;
        let mut nearest = f32::INFINITY;
        for plant in self.within(sight.ground_at(mouse), TALLEST_SEEN) {
            let at = |height: f32| sight.pixel_of(to_world(plant.place, height * plant.size));
            let foot = if plant.kind == PlantKind::Bush { 0.0 } else { 0.2 };
            let away = distance_to_line(mouse, at(foot), at(0.85));
            // The one in front hides those behind it.
            let depth = sight.depth_of(to_world(plant.place, 0.0));
            if away <= (plant.crown() / sight.metres_per_pixel()).max(LEAST_PICK) && depth < nearest {
                (found, nearest) = (Some(plant), depth);
            }
        }
        found
    }

    /// The trees and bushes of a square that nothing built stands in the way of.
    fn standing_in(&self, network: &TrackNetwork, square: Cell) -> Vec<Plant> {
        let clearing = Clearing::in_square(network, square, WOOD_SQUARE);
        let grown = self.grown.get(&square).into_iter().flatten();
        let grown = grown.filter(|p| !network.felled().contains(&cell_of(p.place)) && clearing.is_free(p));
        let planted = network.planted().iter().filter(|p| square_at(p.place, WOOD_SQUARE) == square);
        grown.chain(planted.filter(|p| clearing.is_free_for_planted(p))).copied().collect()
    }
}

/// Lets trees go, or grow back, around whatever has changed.
pub(super) fn show_trees(railway: Res<Railway>, mut plants: ResMut<Plants>, mut scenery: Scenery) {
    let version = Some(railway.network_version());
    if plants.built_for == version {
        return;
    }
    let plants = &mut *plants;
    plants.built_for = version;
    let network = railway.network();

    let mut squares = BTreeSet::new();
    let now = ClearedFor::of(network);
    if plants.seed != Some(railway.seed) {
        plants.seed = Some(railway.seed);
        let half = ceil_to_int(TileGrid::HALF_WORLD_SIZE / WOOD_SQUARE);
        let vegetation = Vegetation { seed: railway.seed };
        squares.extend((-half..half).flat_map(|y| (-half..half).map(move |x| (x, y))));
        plants.grown = squares.iter().map(|square| (*square, vegetation.trees_in(*square))).collect();
        for grass in std::mem::take(&mut plants.grass).into_values() {
            scenery.remove(grass);
        }
        plants.grass_around = None;
    } else {
        let areas = plants.cleared.areas_changed(&now);
        squares.extend(squares_under(&areas, WOOD_SQUARE));
        squares.extend(plants.cleared.squares_changed(&now));
        squares.retain(|square| plants.grown.contains_key(square));
        for square in squares_under(&areas, GRASS_SQUARE) {
            if let Some(grass) = plants.grass.remove(&square) {
                scenery.remove(grass);
                plants.grass_around = None;
            }
        }
    }
    plants.cleared = now;

    for square in squares {
        let standing = plants.standing_in(network, square);
        // Most changes, like refitting track, leave all plants where they are.
        if plants.woods.get(&square).is_some_and(|wood| wood.plants == standing) {
            continue;
        }
        if let Some(model) = plants.woods.remove(&square).and_then(|wood| wood.model) {
            scenery.remove(model);
        }
        let model = (!standing.is_empty()).then(|| scenery.add("Trees", trees(&standing)));
        plants.woods.insert(square, Wood { plants: standing, model });
    }
}

fn trees(plants: &[Plant]) -> Vec<Part> {
    let mut parts = Vec::new();
    for kind in TREES {
        let places: Vec<_> = plants.iter().filter(|p| p.kind == kind).map(place_of).collect();
        if !places.is_empty() {
            let near = Part::crowd(detailed(kind), places.clone(), Crowd::Trees);
            parts.push(near.seen(Seen::Within(DETAILED_WITHIN)).in_film(Seen::Within(DETAILED_IN_FILM)));
            let far = Part::crowd(simple(kind), places, Crowd::Trees).seen(Seen::Beyond(DETAILED_WITHIN));
            parts.push(far.in_film(match kind {
                PlantKind::Bush => Seen::Between(DETAILED_IN_FILM, BUSHES_IN_FILM),
                _ => Seen::Beyond(DETAILED_IN_FILM),
            }));
        }
    }
    parts
}

pub(super) fn show_grass(
    railway: Res<Railway>,
    rig: Single<&CameraRig>,
    film: Res<Film>,
    mut plants: ResMut<Plants>,
    mut scenery: Scenery,
) {
    let (middle, radius) = match film.seat() {
        Some(seat) => (seat.place.xz(), GRASS_IN_FILM),
        // The view reaches twice as far back as it is high, and is almost as wide.
        None if rig.size() <= GRASS_UP_TO => (rig.focus(), rig.size() * 1.4 + GRASS_MOVES),
        None => (rig.focus(), 0.0),
    };
    let is_enough = plants.grass_around.is_some_and(|(place, reach)| {
        if radius == 0.0 {
            reach == 0.0
        } else {
            place.distance(middle) < GRASS_MOVES && (radius - 1.0..radius * 1.5).contains(&reach)
        }
    });
    if is_enough {
        return;
    }
    let plants = &mut *plants;
    plants.grass_around = Some((middle, radius));

    let is_near = |square: Cell, more: f32| {
        let centre = (Vec2::new(square.0 as f32, square.1 as f32) + 0.5) * GRASS_SQUARE;
        radius > 0.0 && centre.distance(middle) < radius + GRASS_SQUARE * 0.71 + more
    };
    plants.grass.retain(|square, grass| {
        let stays = is_near(*square, GRASS_SQUARE);
        if !stays {
            scenery.remove(*grass);
        }
        stays
    });
    if radius == 0.0 {
        return;
    }
    let network = railway.network();
    let vegetation = Vegetation { seed: railway.seed };
    let around = Rect { position: middle, size: Vec2::ZERO }.grow(radius);
    let most = (TileGrid::HALF_WORLD_SIZE / GRASS_SQUARE) as i32;
    for square in squares_under(&[around], GRASS_SQUARE) {
        let is_on_map = [square.0, square.1].into_iter().all(|at| (-most..most).contains(&at));
        if !is_on_map || plants.grass.contains_key(&square) || !is_near(square, 0.0) {
            continue;
        }
        let clearing = Clearing::in_square(network, square, GRASS_SQUARE);
        let grown = vegetation.grass_in(square);
        let places: Vec<_> = grown.iter().filter(|plant| clearing.is_free(plant)).map(place_of).collect();
        let parts = if places.is_empty() {
            Vec::new()
        } else {
            vec![Part::crowd(detailed(PlantKind::Grass), places, Crowd::Grass).shadowless()]
        };
        plants.grass.insert(square, scenery.add("Grass", parts));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::tracks::TrackEquipment;

    #[test]
    fn only_the_ground_around_a_change_is_looked_at_again() {
        let mut railway = Railway::default();
        let before = ClearedFor::of(railway.network());
        assert!(before.areas_changed(&before.clone()).is_empty());
        railway.fleet.edit(|network| {
            let curve = TrackCurve::new(Vec2::ZERO, 0.0, 100.0, 0.0);
            let (start, end) = (network.anchor_at(curve.start, 1.0), network.anchor_at(curve.end(), 1.0));
            network.build(start, end, vec![curve], TrackEquipment::default());
        });
        let now = ClearedFor::of(railway.network());
        for (from, to) in [(&before, &now), (&now, &before)] {
            let areas = from.areas_changed(to);
            assert_eq!(squares_under(&areas, WOOD_SQUARE), BTreeSet::from([(-1, -1), (-1, 0), (0, -1), (0, 0)]));
            assert!(from.squares_changed(to).is_empty());
        }
    }
}
