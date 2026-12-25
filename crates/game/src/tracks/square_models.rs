//! Draws all things that lie in one square of the map as one model, and builds it anew when one
//! of them changes. Every model costs time in every frame, however small it is.

use crate::model::Part;
use crate::scenery::Scenery;
use bevy::ecs::entity::Entity;
use sim::math::floor_to_int;
use sim::tracks::TrackSegment;
use std::collections::BTreeMap;

/// Larger ones are fewer, but more of what they hold is out of sight.
const SIDE: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Square {
    At(i32, i32),
    /// What is longer than a square has a model of its own.
    Alone(i32),
}

pub struct SquareModels<T> {
    name: &'static str,
    segment_of: fn(&T) -> &TrackSegment,
    build: fn(&[T]) -> Vec<Part>,
    models: BTreeMap<Square, (Vec<T>, Entity)>,
}

impl<T: Clone + PartialEq> SquareModels<T> {
    pub fn new(name: &'static str, segment_of: fn(&T) -> &TrackSegment, build: fn(&[T]) -> Vec<Part>) -> Self {
        Self { name, segment_of, build, models: BTreeMap::new() }
    }

    /// Things have to come in the order of their segments' ids.
    pub fn show<'a>(&mut self, scenery: &mut Scenery, things: impl IntoIterator<Item = &'a T>)
    where
        T: 'a,
    {
        let mut squares: BTreeMap<Square, Vec<T>> = BTreeMap::new();
        for thing in things {
            squares.entry(square_of((self.segment_of)(thing))).or_default().push(thing.clone());
        }
        self.models.retain(|square, (shown, model)| {
            let is_current = squares.get(square) == Some(shown);
            if !is_current {
                scenery.remove(*model);
            }
            is_current
        });
        for (square, inside) in squares {
            if !self.models.contains_key(&square) {
                let model = scenery.add(self.name, (self.build)(&inside));
                self.models.insert(square, (inside, model));
            }
        }
    }
}

/// The square of its middle.
fn square_of(segment: &TrackSegment) -> Square {
    let curve = &segment.curve;
    if curve.length > SIDE {
        return Square::Alone(segment.id);
    }
    let middle = curve.point_at(curve.length / 2.0) / SIDE;
    Square::At(floor_to_int(middle.x), floor_to_int(middle.y))
}
