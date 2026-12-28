//! Shows trees and bushes everywhere, but grass only near the camera. Does nothing while neither
//! the camera moves nor anything is built.

use super::plant_models::{detailed, place_of, simple};
use crate::camera_rig::{CameraRig, Sight, distance_to_line};
use crate::film::Film;
use crate::model::{Crowd, Part, Seen};
use crate::parallel;
use crate::railway::{Railway, Turn, Version};
use crate::scenery::Scenery;
use crate::terrain::tiles_changed;
use crate::tracks::to_world;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use glam::Vec2;
use imbl::ordmap::DiffItem;
use imbl::{OrdMap, OrdSet};
use sim::map::{
    Cell, Clearing, GRASS_SQUARE, Map, Plant, PlantKind, Vegetation, WOOD_SQUARE, cell_of, square_at, square_of,
};
use sim::math::{Rect, ceil_to_int};
use sim::stations::{Crosswalk, Platform, StationBuilding};
use sim::tile_grid::{GroundType, TileGrid};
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
/// So many squares of grass, and of trees, are built in one frame. All at once would hold up the view for a moment.
const GRASS_AT_ONCE: usize = 16;
const WOODS_AT_ONCE: usize = 24;
/// Frames after which it is found out where the trees of a new game are.
const TREES_AFTER: u32 = 3;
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
    map: Option<Map>,
    /// What grows by itself in every square, before anything is cleared.
    grown: BTreeMap<Cell, Vec<Plant>>,
    woods: BTreeMap<Cell, Wood>,
    cleared: ClearedFor,
    grass: BTreeMap<Cell, Entity>,
    /// Squares whose trees and grass are still to be shown, or to be shown anew. Until then the old ones stay.
    woods_due: BTreeSet<Cell>,
    grass_due: BTreeSet<Cell>,
    /// Where grass was shown last, and how far around.
    grass_around: Option<(Vec2, f32)>,
    /// The painted ground it was shown on.
    ground: OrdMap<i32, GroundType>,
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
    /// Leaves everything out, for another map.
    fn clear(&mut self, scenery: &mut Scenery) {
        let old = std::mem::take(self);
        let woods = old.woods.into_values().filter_map(|wood| wood.model);
        for model in woods.chain(old.grass.into_values()) {
            scenery.remove(model);
        }
    }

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
pub(super) fn show_trees(
    railway: Res<Railway>,
    mut plants: ResMut<Plants>,
    mut scenery: Scenery,
    mut turn: Local<Turn>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let version = Some(railway.network_version());
    if plants.built_for == version {
        return;
    }
    let plants = &mut *plants;
    if plants.map.is_some_and(|map| map != *railway.map()) {
        plants.clear(&mut scenery);
    }
    if !turn.has_come(railway.network_version(), TREES_AFTER) {
        redraw.write(RequestRedraw);
        return;
    }
    plants.built_for = version;
    let network = railway.network();

    let mut squares = BTreeSet::new();
    let now = ClearedFor::of(network);
    if plants.map != Some(*railway.map()) {
        plants.map = Some(*railway.map());
        let half = ceil_to_int(railway.map().half_size() / WOOD_SQUARE);
        let vegetation = Vegetation { map: *railway.map() };
        squares.extend((-half..half).flat_map(|y| (-half..half).map(move |x| (x, y))));
        let all: Vec<Cell> = squares.iter().copied().collect();
        let grown = parallel::map(&all, |square| vegetation.trees_in(*square));
        plants.grown = all.into_iter().zip(grown).collect();
    } else {
        let areas = plants.cleared.areas_changed(&now);
        squares.extend(squares_under(&areas, WOOD_SQUARE));
        squares.extend(plants.cleared.squares_changed(&now));
        squares.retain(|square| plants.grown.contains_key(square));
        for square in squares_under(&areas, GRASS_SQUARE) {
            if plants.grass.contains_key(&square) {
                plants.grass_due.insert(square);
            }
        }
    }
    plants.cleared = now;

    let squares: Vec<Cell> = squares.into_iter().collect();
    let standing = parallel::map(&squares, |square| plants.standing_in(network, *square));
    for (square, standing) in squares.into_iter().zip(standing) {
        let wood = plants.woods.entry(square).or_insert(Wood { plants: Vec::new(), model: None });
        // Most changes, like refitting track, leave all plants where they are.
        if wood.plants != standing {
            wood.plants = standing;
            plants.woods_due.insert(square);
        }
    }
}

/// Shows what trees are due, the nearest first.
pub(super) fn build_woods(mut plants: ResMut<Plants>, mut scenery: Scenery, mut redraw: MessageWriter<RequestRedraw>) {
    if plants.woods_due.is_empty() {
        return;
    }
    let plants = &mut *plants;
    let squares = take_nearest(&mut plants.woods_due, scenery.focus(), WOOD_SQUARE, WOODS_AT_ONCE);
    let built = parallel::map(&squares, |square| trees(&plants.woods[square].plants));
    for (square, parts) in squares.into_iter().zip(built) {
        let model = (!parts.is_empty()).then(|| scenery.add("Trees", parts));
        let wood = plants.woods.get_mut(&square).expect("only squares with a wood are due");
        if let Some(old) = std::mem::replace(&mut wood.model, model) {
            scenery.remove(old);
        }
    }
    redraw.write(RequestRedraw);
}

/// Takes at most so many squares out, those nearest to a place.
fn take_nearest(squares: &mut BTreeSet<Cell>, to: Vec2, side: f32, most: usize) -> Vec<Cell> {
    if squares.len() <= most {
        return std::mem::take(squares).into_iter().collect();
    }
    let mut nearest: Vec<Cell> = squares.iter().copied().collect();
    nearest.sort_by(|a, b| {
        let away = |square: &Cell| middle_of(*square, side).distance_squared(to);
        away(a).total_cmp(&away(b))
    });
    nearest.truncate(most);
    for square in &nearest {
        squares.remove(square);
    }
    nearest
}

fn middle_of(square: Cell, side: f32) -> Vec2 {
    (Vec2::new(square.0 as f32, square.1 as f32) + 0.5) * side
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

/// Decides where there is to be grass, and shows some of what is due, the nearest first.
pub(super) fn show_grass(
    railway: Res<Railway>,
    rig: Single<&CameraRig>,
    film: Res<Film>,
    mut plants: ResMut<Plants>,
    mut scenery: Scenery,
    mut redraw: MessageWriter<RequestRedraw>,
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
    let ground = railway.network().ground();
    if is_enough && plants.grass_due.is_empty() && ground.ptr_eq(&plants.ground) {
        return;
    }
    let plants = &mut *plants;
    for tile in tiles_changed(&plants.ground, ground) {
        let area = Rect { position: railway.map().middle_of(tile), size: Vec2::ZERO }.grow(TileGrid::TILE_SIZE / 2.0);
        let squares = squares_under(&[area], GRASS_SQUARE);
        plants.grass_due.extend(squares.into_iter().filter(|square| plants.grass.contains_key(square)));
    }
    plants.ground = ground.clone();
    if !is_enough {
        plants.grass_around = Some((middle, radius));
        plan_grass(plants, *railway.map(), middle, radius, &mut scenery);
    }

    let squares = take_nearest(&mut plants.grass_due, middle, GRASS_SQUARE, GRASS_AT_ONCE);
    let network = railway.network();
    let vegetation = Vegetation { map: *railway.map() };
    let tufts = parallel::map(&squares, |square| {
        let clearing = Clearing::in_square(network, *square, GRASS_SQUARE);
        let grown = vegetation.grass_in(*square);
        let is_on_grass = |plant: &&Plant| !network.ground().contains_key(&network.map().tile_at(plant.place));
        let tufts = grown.iter().filter(is_on_grass).filter(|plant| clearing.is_free(plant));
        tufts.map(place_of).collect::<Vec<_>>()
    });
    for (square, places) in squares.into_iter().zip(tufts) {
        let parts = if places.is_empty() {
            Vec::new()
        } else {
            vec![Part::crowd(detailed(PlantKind::Grass), places, Crowd::Grass).shadowless()]
        };
        if let Some(old) = plants.grass.insert(square, scenery.add("Grass", parts)) {
            scenery.remove(old);
        }
    }
    if !plants.grass_due.is_empty() {
        redraw.write(RequestRedraw);
    }
}

/// Lets grass go that is too far from a place now, and notes what is missing around it.
fn plan_grass(plants: &mut Plants, map: Map, middle: Vec2, radius: f32, scenery: &mut Scenery) {
    let is_near = |square: Cell, more: f32| {
        radius > 0.0 && middle_of(square, GRASS_SQUARE).distance(middle) < radius + GRASS_SQUARE * 0.71 + more
    };
    plants.grass.retain(|square, grass| {
        let stays = is_near(*square, GRASS_SQUARE);
        if !stays {
            scenery.remove(*grass);
        }
        stays
    });
    // Of what was due, only squares that are to be shown anew still are.
    plants.grass_due.retain(|square| plants.grass.contains_key(square));
    let around = Rect { position: middle, size: Vec2::ZERO }.grow(radius);
    let most = (map.half_size() / GRASS_SQUARE) as i32;
    for square in squares_under(&[around], GRASS_SQUARE) {
        let is_on_map = [square.0, square.1].into_iter().all(|at| (-most..most).contains(&at));
        if is_on_map && !plants.grass.contains_key(&square) && is_near(square, 0.0) {
            plants.grass_due.insert(square);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::tracks::TrackEquipment;

    #[test]
    fn the_nearest_squares_come_first_and_all_come_once() {
        let all: BTreeSet<Cell> = (-4..4).flat_map(|y| (-4..4).map(move |x| (x, y))).collect();
        let (mut due, mut taken, mut last) = (all.clone(), Vec::new(), 0.0);
        while !due.is_empty() {
            let some = take_nearest(&mut due, Vec2::new(16.0, 16.0), GRASS_SQUARE, 10);
            assert!(some.len() == 10 || due.is_empty());
            for square in &some {
                let away = middle_of(*square, GRASS_SQUARE).distance(Vec2::new(16.0, 16.0));
                // Within the last portion, that is all there was, they need no order.
                assert!(away >= last || due.is_empty());
                last = away.max(last);
            }
            taken.extend(some);
        }
        assert_eq!((taken.len(), BTreeSet::from_iter(taken)), (all.len(), all));
    }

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
