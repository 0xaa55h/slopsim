//! Works out which trees and bushes would be planted by the player.

use super::{Cell, Clearing, Plant, PlantKind, chance, square_at};
use crate::math::{Vec2, lerp};
use crate::tracks::TrackNetwork;
use std::f32::consts::TAU;

// Metres between those planted together, and the least there may be between any two.
const TREE_STEP: f32 = 6.0;
const BUSH_STEP: f32 = 3.0;
const LEAST_GAP: f32 = 1.2;
// So that they do not repeat the ones that grow by themselves.
const SEED: i32 = 7919;

/// A single one, exactly here. None if something is in its way.
/// Without a `kind` it is any tree. Each `variant` has its own size and look.
pub fn plan_one(
    network: &TrackNetwork,
    standing: &[Plant],
    kind: Option<PlantKind>,
    place: Vec2,
    variant: i32,
) -> Option<Plant> {
    let plant = grown(kind, place, (variant, 0));
    let is_free = Clearing::around(network, place, 0.0).is_free_for_planted(&plant)
        && !standing.iter().any(|p| p.place.distance(place) < LEAST_GAP);
    is_free.then_some(plant)
}

/// As many as there is room for in a circle. Planning the same place again gives nothing more.
pub fn plan_many(
    network: &TrackNetwork,
    standing: &[Plant],
    kind: Option<PlantKind>,
    centre: Vec2,
    radius: f32,
) -> Vec<Plant> {
    let clearing = Clearing::around(network, centre, radius);
    let step = if kind == Some(PlantKind::Bush) { BUSH_STEP } else { TREE_STEP };
    let from = square_at(centre - Vec2::splat(radius), step);
    let to = square_at(centre + Vec2::splat(radius), step);
    let mut plants = Vec::new();
    for y in from.1..=to.1 {
        for x in from.0..=to.0 {
            let cell = (x, y);
            let aside = Vec2::new(0.15 + 0.7 * chance(cell, 1, SEED), 0.15 + 0.7 * chance(cell, 2, SEED));
            let place = (Vec2::new(x as f32, y as f32) + aside) * step;
            if place.distance(centre) > radius || standing.iter().any(|o| o.place.distance(place) < step * 0.6) {
                continue;
            }
            let plant = grown(kind, place, cell);
            if clearing.is_free_for_planted(&plant) {
                plants.push(plant);
            }
        }
    }
    plants
}

fn grown(wanted: Option<PlantKind>, place: Vec2, cell: Cell) -> Plant {
    let kind = wanted.unwrap_or_else(|| match chance(cell, 3, SEED) {
        ..0.4 => PlantKind::Spruce,
        ..0.8 => PlantKind::Oak,
        _ => PlantKind::Birch,
    });
    let (least, most) = kind.sizes();
    Plant {
        kind,
        place,
        size: lerp(least, most, chance(cell, 4, SEED)),
        turn: chance(cell, 5, SEED) * TAU,
        tone: chance(cell, 6, SEED),
    }
}
