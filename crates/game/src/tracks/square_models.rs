//! Draws all things that lie in one square of the map as one model, and builds it anew when one
//! of them changes. Every model costs time in every frame, however small it is.

use crate::model::Part;
use crate::parallel;
use crate::scenery::Scenery;
use bevy::ecs::entity::Entity;
use sim::math::floor_to_int;
use sim::tracks::TrackSegment;
use std::collections::BTreeMap;

/// Larger ones are fewer, but more of what they hold is out of sight.
const SIDE: f32 = 120.0;
/// So many models at most are built in one frame. An edit seldom changes more, but a whole map has hundreds.
const MOST_AT_ONCE: usize = 12;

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
    /// What is still to be built, or to be built anew.
    due: BTreeMap<Square, Vec<T>>,
}

impl<T: Clone + PartialEq + Sync> SquareModels<T> {
    pub fn new(name: &'static str, segment_of: fn(&T) -> &TrackSegment, build: fn(&[T]) -> Vec<Part>) -> Self {
        Self { name, segment_of, build, models: BTreeMap::new(), due: BTreeMap::new() }
    }

    /// Leaves everything out, for another game.
    pub fn clear(&mut self, scenery: &mut Scenery) {
        self.due.clear();
        for (_, model) in std::mem::take(&mut self.models).into_values() {
            scenery.remove(model);
        }
    }

    /// Tells what there is to be shown. Things have to come in the order of their segments' ids.
    pub fn plan<'a>(&mut self, scenery: &mut Scenery, things: impl IntoIterator<Item = &'a T>)
    where
        T: 'a,
    {
        let mut squares: BTreeMap<Square, Vec<T>> = BTreeMap::new();
        for thing in things {
            squares.entry(square_of((self.segment_of)(thing))).or_default().push(thing.clone());
        }
        self.models.retain(|square, (_, model)| {
            let is_there = squares.contains_key(square);
            if !is_there {
                scenery.remove(*model);
            }
            is_there
        });
        squares.retain(|square, inside| self.models.get(square).is_none_or(|(shown, _)| shown != inside));
        self.due = squares;
    }

    /// Builds what is due, the nearest first. Whether there was anything.
    pub fn build_some(&mut self, scenery: &mut Scenery) -> bool {
        if self.due.is_empty() {
            return false;
        }
        let mut squares: Vec<Square> = self.due.keys().copied().collect();
        if squares.len() > MOST_AT_ONCE {
            let focus = scenery.focus();
            let away = |square: &Square| {
                let first = (self.segment_of)(&self.due[square][0]);
                first.curve.point_at(first.curve.length / 2.0).distance_squared(focus)
            };
            squares.sort_by_cached_key(|square| away(square) as u64);
            squares.truncate(MOST_AT_ONCE);
        }
        let due: Vec<(Square, Vec<T>)> =
            squares.into_iter().filter_map(|square| self.due.remove_entry(&square)).collect();
        let build = self.build;
        let built = parallel::map(&due, |(_, inside)| build(inside));
        for ((square, inside), parts) in due.into_iter().zip(built) {
            let model = scenery.add(self.name, parts);
            if let Some((_, old)) = self.models.insert(square, (inside, model)) {
                scenery.remove(old);
            }
        }
        true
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
