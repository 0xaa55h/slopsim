use super::tunnels::{Tunnel, generate_tunnels};
use crate::math::{Vec2, direction, right_of};
use crate::tile_grid::TileGrid;
use crate::tracks::TrackCurve;

/// The ground a game is played on. What is there before anything is built follows from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Map {
    /// Decides where its tunnels and woods are.
    pub seed: i32,
    /// Along each of its sides.
    pub tiles: i32,
    /// Real places have none, as their own track leads to the edges.
    pub has_tunnels: bool,
}

impl Default for Map {
    fn default() -> Self {
        Self::of(1)
    }
}

impl Map {
    pub const TILES: i32 = 1024;
    /// Woods and the picture of the ground grow with the square of it.
    pub const MOST_TILES: i32 = 2048;

    /// Of the usual size.
    pub const fn of(seed: i32) -> Self {
        Self { seed, tiles: Self::TILES, has_tunnels: true }
    }

    /// Metres along each of its sides.
    pub fn size(&self) -> f32 {
        self.tiles as f32 * TileGrid::TILE_SIZE
    }

    /// Metres from its middle, where places are counted from, to its edges.
    pub fn half_size(&self) -> f32 {
        self.size() / 2.0
    }

    /// Whether a place lies on it, and at least so many metres from its edges.
    pub fn has(&self, point: Vec2, margin: f32) -> bool {
        point.abs().max_element() <= self.half_size() - margin
    }

    /// The number of the tile at a place, row by row from the corner in the north-west. Places outside have the nearest.
    pub fn tile_at(&self, point: Vec2) -> i32 {
        let place = ((point + self.half_size()) / TileGrid::TILE_SIZE).floor();
        let [x, y] = [place.x, place.y].map(|at| (at as i32).clamp(0, self.tiles - 1));
        y * self.tiles + x
    }

    /// The tiles whose middle lies in a circle, in order. Without a radius it is the one at that place.
    pub fn tiles_within(&self, middle: Vec2, radius: f32) -> Vec<i32> {
        if radius <= 0.0 {
            return vec![self.tile_at(middle)];
        }
        let [from, to] = [middle - radius, middle + radius].map(|corner| self.tile_at(corner));
        let (rows, columns) = (from / self.tiles..=to / self.tiles, from % self.tiles..=to % self.tiles);
        let tiles = rows.flat_map(|y| columns.clone().map(move |x| y * self.tiles + x));
        tiles.filter(|tile| self.middle_of(*tile).distance(middle) <= radius).collect()
    }

    /// The place in the middle of a tile.
    pub fn middle_of(&self, tile: i32) -> Vec2 {
        Vec2::new((tile % self.tiles) as f32 + 0.5, (tile / self.tiles) as f32 + 0.5) * TileGrid::TILE_SIZE
            - self.half_size()
    }

    /// Two on opposite edges, or none.
    pub fn tunnels(&self) -> Vec<Tunnel> {
        if self.has_tunnels { generate_tunnels(self).into() } else { Vec::new() }
    }

    /// Both tracks of a line from one tunnel to the other: straight out of them, and between in two wide arcs.
    pub fn main_line(&self) -> Vec<Vec<TrackCurve>> {
        const STRAIGHT: f32 = 250.0;
        let [first, second] = self.tunnels()[..] else { return Vec::new() };
        let (heading, side) = (first.heading, right_of(first.heading));
        let left = first.tracks()[0].end();
        let mouth = |tunnel: &Tunnel| tunnel.portal + direction(tunnel.heading) * Tunnel::TRACK_OUTSIDE;
        let between = mouth(&second) - mouth(&first);
        let (along, across) = (between.dot(direction(heading)), between.dot(side));
        let mut curves = vec![TrackCurve::new(left, heading, STRAIGHT, 0.0)];
        if across.abs() < 1.0 {
            curves[0].length = along;
        } else {
            let reach = along - 2.0 * STRAIGHT;
            let turn = 2.0 * (across / reach).atan();
            let radius = reach / 2.0 / turn.sin();
            let arc = |from: &TrackCurve, way: f32| {
                TrackCurve::new(from.end(), from.end_heading(), (radius * turn).abs(), way / radius)
            };
            curves.push(arc(&curves[0], 1.0));
            curves.push(arc(&curves[1], -1.0));
            curves.push(TrackCurve::new(curves[2].end(), heading, STRAIGHT, 0.0));
        }
        let right = curves.iter().map(|c| c.offset(Tunnel::TRACK_SPACING).expect("its arcs are wide")).collect();
        vec![curves, right]
    }
}
