//! The ground a station takes up: all of its track, platforms and buildings and what lies between them, cut straight where its
//! entry signals stand.

use super::StationLayout;
use crate::math::{Vec2, vec2};
use crate::tracks::{TrackCurve, TrackNetwork, spread};
use std::collections::BTreeMap;

/// Metres from the outermost things to the border.
const AROUND: f32 = 9.0;
/// Ground between two things belongs to it if they are at most twice this far apart.
const BRIDGED: f32 = 45.0;
/// Between the points that the border is worked out at.
const CELL: f32 = 3.0;
const FAR: f32 = 1e9;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StationArea {
    /// Closed lines around it, with the station to their right when seen from above.
    pub borders: Vec<Vec<Vec2>>,
    /// Three corners each.
    pub triangles: Vec<[Vec2; 3]>,
}

/// Between two points next to each other, by their columns and rows.
type Side = ((usize, usize), (usize, usize));

/// Evenly spaced points, row by row.
#[derive(Clone, Copy)]
struct Grid {
    low: Vec2,
    columns: usize,
    rows: usize,
}

/// What is inside has more than 0.
struct Field {
    grid: Grid,
    values: Vec<f32>,
}

impl StationArea {
    pub fn of(network: &TrackNetwork, station: &StationLayout) -> Self {
        let points = points_of(network, station);
        if points.is_empty() {
            return Self::default();
        }
        let room = Vec2::splat(AROUND + BRIDGED + 3.0 * CELL);
        let low = points.iter().copied().fold(Vec2::INFINITY, Vec2::min) - room;
        let high = points.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max) + room;
        let size = ((high - low) / CELL).ceil();
        let grid = Grid { low, columns: size.x as usize + 1, rows: size.y as usize + 1 };
        let away = grid.away_from(&points);
        // Everything within reach, and then back by the same from what is out of reach.
        let reach = AROUND + BRIDGED;
        let nearest = grid.nearest(|i| away[i] > reach);
        let values = (0..away.len()).map(|i| {
            let Some(outside) = nearest[i] else { return reach };
            // The border of what is within reach runs between the points, not through them.
            let excess = (away[outside] - reach).min(CELL);
            grid.place(i).distance(grid.place(outside)) - excess - BRIDGED
        });
        let mut inside = Field { grid, values: values.collect() };
        inside.smooth();
        inside.fill_holes();
        // Halfway to track that is not a part of it. That is straight across the track where one goes over into the other.
        let is_other = |id: &&i32| !station.segments.contains(id);
        let others: Vec<Vec2> = network
            .segments()
            .keys()
            .filter(is_other)
            .flat_map(|id| points_on(network.curve(*id)))
            .filter(|point| point.cmpgt(low).all() && point.cmplt(high).all())
            .collect();
        if !others.is_empty() {
            let away_from_others = grid.away_from(&others);
            for (value, (other, own)) in inside.values.iter_mut().zip(away_from_others.iter().zip(&away)) {
                *value = value.min((other - own) / 2.0);
            }
        }
        Self { borders: inside.borders(), triangles: inside.triangles() }
    }

    pub fn contains(&self, point: Vec2) -> bool {
        let crosses = |a: Vec2, b: Vec2| {
            (a.y > point.y) != (b.y > point.y) && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        };
        let sides = self.borders.iter().flat_map(|line| line.iter().zip(line.iter().cycle().skip(1)));
        sides.filter(|(a, b)| crosses(**a, **b)).count() % 2 == 1
    }
}

/// Points all over what belongs to a station.
fn points_of(network: &TrackNetwork, station: &StationLayout) -> Vec<Vec2> {
    let mut points = Vec::new();
    for id in &station.segments {
        points.extend(points_on(network.curve(*id)));
    }
    for id in &station.platforms {
        let platform = &network.platforms()[id];
        for along in spread(platform.length(), CELL) {
            points.extend([0.0, 1.0].map(|share| platform.point_at(along, platform.width_at(along) * share)));
        }
    }
    points.extend(station.buildings.iter().flat_map(|id| network.buildings()[id].points(CELL)));
    points
}

fn points_on(curve: &TrackCurve) -> impl Iterator<Item = Vec2> + '_ {
    [curve.point_at(0.0), curve.end()].into_iter().chain(spread(curve.length, CELL).map(|at| curve.point_at(at)))
}

impl Grid {
    fn place(&self, i: usize) -> Vec2 {
        self.low + vec2((i % self.columns) as f32, (i / self.columns) as f32) * CELL
    }

    /// Metres from everywhere to the nearest of some things.
    fn away_from(&self, things: &[Vec2]) -> Vec<f32> {
        // Each stands for all that are as near to the same point.
        let mut found: Vec<Option<Vec2>> = vec![None; self.columns * self.rows];
        for thing in things {
            let cell = ((*thing - self.low) / CELL).round();
            let i = (cell.y as usize).min(self.rows - 1) * self.columns + (cell.x as usize).min(self.columns - 1);
            if found[i].is_none_or(|known| thing.distance(self.place(i)) < known.distance(self.place(i))) {
                found[i] = Some(*thing);
            }
        }
        let nearest = self.nearest(|i| found[i].is_some());
        let away = |(i, nearest): (usize, Option<usize>)| {
            nearest.and_then(|nearest| found[nearest]).map_or(FAR, |thing| thing.distance(self.place(i)))
        };
        nearest.into_iter().enumerate().map(away).collect()
    }

    /// For every point the nearest one that is marked, if any is.
    fn nearest(&self, is_marked: impl Fn(usize) -> bool) -> Vec<Option<usize>> {
        let count = self.columns * self.rows;
        // First within every column, and then across.
        let (mut squares, mut rows) = (vec![FAR; count], vec![0; count]);
        let mut line = vec![0.0; self.rows];
        for column in 0..self.columns {
            for (row, value) in line.iter_mut().enumerate() {
                *value = if is_marked(row * self.columns + column) { 0.0 } else { FAR };
            }
            for (row, (from, square)) in nearest_squares(&line).into_iter().enumerate() {
                (squares[row * self.columns + column], rows[row * self.columns + column]) = (square, from);
            }
        }
        let mut nearest = Vec::with_capacity(count);
        for row in 0..self.rows {
            let first = row * self.columns;
            for (column, square) in nearest_squares(&squares[first..first + self.columns]) {
                nearest.push((square < FAR / 2.0).then(|| rows[first + column] * self.columns + column));
            }
        }
        nearest
    }
}

impl Field {
    fn place(&self, column: usize, row: usize) -> Vec2 {
        self.grid.place(row * self.grid.columns + column)
    }

    fn at(&self, column: usize, row: usize) -> f32 {
        self.values[row * self.grid.columns + column]
    }

    /// Takes away small steps, which come from putting everything on evenly spaced points.
    fn smooth(&mut self) {
        const PASSES: usize = 8;
        let columns = self.grid.columns;
        for _ in 0..PASSES {
            for step in [1, columns] {
                let before = self.values.clone();
                for (i, value) in self.values.iter_mut().enumerate().skip(step).take(before.len() - 2 * step) {
                    *value = (before[i - step] + 2.0 * before[i] + before[i + step]) / 4.0;
                }
            }
        }
    }

    /// What the station lies all around of is a part of it.
    fn fill_holes(&mut self) {
        let mut is_outside = vec![false; self.values.len()];
        // Nothing of it reaches the first point.
        let mut open = vec![0];
        is_outside[0] = true;
        while let Some(i) = open.pop() {
            let (column, row) = (i % self.grid.columns, i / self.grid.columns);
            let beside = [
                (column > 0).then(|| i - 1),
                (column + 1 < self.grid.columns).then(|| i + 1),
                (row > 0).then(|| i - self.grid.columns),
                (row + 1 < self.grid.rows).then(|| i + self.grid.columns),
            ];
            for next in beside.into_iter().flatten() {
                if !is_outside[next] && self.values[next] <= 0.0 {
                    is_outside[next] = true;
                    open.push(next);
                }
            }
        }
        for (value, is_outside) in self.values.iter_mut().zip(is_outside) {
            if !is_outside {
                *value = value.max(CELL);
            }
        }
    }

    /// Where the border crosses the way between two points.
    fn crossing(&self, a: (usize, usize), b: (usize, usize)) -> Vec2 {
        // The same from both sides, so that the pieces of the border meet.
        let (a, b) = (a.min(b), a.max(b));
        let (from, to) = (self.at(a.0, a.1), self.at(b.0, b.1));
        self.place(a.0, a.1).lerp(self.place(b.0, b.1), (from / (from - to)).clamp(0.0, 1.0))
    }

    /// The part of the square after a point that is inside, as the corners around it. Those on the border come with the side of
    /// the square that they are on.
    fn cut_square(&self, column: usize, row: usize) -> Vec<(Vec2, Option<Side>)> {
        let corners = [(column, row), (column + 1, row), (column + 1, row + 1), (column, row + 1)];
        let mut around = Vec::new();
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let (is_in, is_next_in) = (self.at(a.0, a.1) > 0.0, self.at(b.0, b.1) > 0.0);
            if is_in {
                around.push((self.place(a.0, a.1), None));
            }
            if is_in != is_next_in {
                around.push((self.crossing(a, b), Some((a.min(b), a.max(b)))));
            }
        }
        around
    }

    fn triangles(&self) -> Vec<[Vec2; 3]> {
        let mut triangles = Vec::new();
        for row in 0..self.grid.rows - 1 {
            // Squares that are wholly inside make one strip.
            let mut strip: Option<usize> = None;
            for column in 0..self.grid.columns {
                let is_last = column + 1 == self.grid.columns;
                let count = |column: usize| {
                    let corners = [(column, row), (column + 1, row), (column + 1, row + 1), (column, row + 1)];
                    corners.into_iter().filter(|(c, r)| self.at(*c, *r) > 0.0).count()
                };
                let inside = if is_last { 0 } else { count(column) };
                if inside == 4 {
                    strip.get_or_insert(column);
                    continue;
                }
                if let Some(first) = strip.take() {
                    let [a, b] = [first, column].map(|column| self.place(column, row));
                    let [d, c] = [first, column].map(|column| self.place(column, row + 1));
                    triangles.extend([[a, b, c], [a, c, d]]);
                }
                if inside > 0 {
                    let around = self.cut_square(column, row);
                    triangles.extend((1..around.len() - 1).map(|i| [around[0].0, around[i].0, around[i + 1].0]));
                }
            }
        }
        triangles
    }

    fn borders(&self) -> Vec<Vec<Vec2>> {
        let mut next: BTreeMap<Side, (Side, Vec2)> = BTreeMap::new();
        for row in 0..self.grid.rows - 1 {
            for column in 0..self.grid.columns - 1 {
                let around = self.cut_square(column, row);
                // Where it leaves the station, up to where it comes back.
                for i in 0..around.len() {
                    let (from, to) = (around[i], around[(i + 1) % around.len()]);
                    if let ((_, Some(side)), (place, Some(other))) = (from, to) {
                        next.insert(side, (other, place));
                    }
                }
            }
        }
        let mut lines = Vec::new();
        while let Some((_, (mut side, place))) = next.pop_first() {
            let mut line = vec![place];
            while let Some((other, place)) = next.remove(&side) {
                line.push(place);
                side = other;
            }
            if line.len() > 3 {
                lines.push(simplified(&line));
            }
        }
        lines
    }
}

/// Leaves out points of a closed line that lie nearly between their neighbours.
fn simplified(line: &[Vec2]) -> Vec<Vec2> {
    const OFF: f32 = 0.12;
    let mut kept = vec![line[0]];
    let mut from = 0;
    for to in 2..line.len() {
        let (a, b) = (line[from], line[to]);
        let along = (b - a).normalize_or_zero();
        let is_straight = line[from + 1..to].iter().all(|point| (*point - a).perp_dot(along).abs() < OFF);
        if !is_straight || to - from > 40 {
            from = to - 1;
            kept.push(line[from]);
        }
    }
    kept
}

/// For each place in a row the one whose value plus the square of how far away it is is the least, and that sum.
fn nearest_squares(values: &[f32]) -> Vec<(usize, f32)> {
    // The lowest of parabolas that stand over all places (Felzenszwalb and Huttenlocher).
    let meet = |a: usize, b: usize| {
        let height = |i: usize| f64::from(values[i]) + (i * i) as f64;
        (height(b) - height(a)) / (2.0 * (b as f64 - a as f64))
    };
    let mut lowest: Vec<(usize, f64)> = Vec::new();
    for i in 0..values.len() {
        let mut from = f64::NEG_INFINITY;
        while let Some((last, begins)) = lowest.last() {
            from = meet(*last, i);
            if from > *begins {
                break;
            }
            lowest.pop();
            from = f64::NEG_INFINITY;
        }
        lowest.push((i, from));
    }
    let mut at = 0;
    (0..values.len())
        .map(|i| {
            while at + 1 < lowest.len() && lowest[at + 1].1 < i as f64 {
                at += 1;
            }
            let away = i as f32 - lowest[at].0 as f32;
            (lowest[at].0, values[lowest[at].0] + away * away)
        })
        .collect()
}
