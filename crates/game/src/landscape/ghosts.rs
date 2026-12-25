//! Plants that do not stand yet.

use super::plant_models::{detailed, place_of};
use crate::model::{Crowd, Part};
use sim::map::{Plant, PlantKind};

/// They come and go with the mouse, like grass does with the camera, so they are kept together.
pub fn ghosts_of(plants: &[Plant]) -> Vec<Part> {
    let kinds = [PlantKind::Spruce, PlantKind::Oak, PlantKind::Birch, PlantKind::Bush];
    let parts = kinds.into_iter().filter_map(|kind| {
        let places: Vec<_> = plants.iter().filter(|plant| plant.kind == kind).map(place_of).collect();
        (!places.is_empty()).then(|| Part::crowd(detailed(kind), places, Crowd::Grass))
    });
    parts.collect()
}
