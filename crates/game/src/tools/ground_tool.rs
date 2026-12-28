//! Paints the ground tile by tile, or all within a circle. Dragging goes on with it.

use super::glow::Glow;
use super::options::Options;
use super::scene::{Preview, Scene};
use glam::Vec2;
use sim::map::Map;
use sim::math::ceil_to_int;
use sim::tile_grid::TileGrid;
use sim::tracks::TrackCurve;
use sim::trains::Fleet;

/// Painting that goes on for as long as the button is held.
#[derive(Clone, Copy, Debug)]
struct Stroke {
    last: Vec2,
    /// What comes now is undone together with what it has painted already.
    has_painted: bool,
}

#[derive(Debug, Default)]
pub struct GroundTool {
    stroke: Option<Stroke>,
}

impl GroundTool {
    pub fn is_working(&self) -> bool {
        self.stroke.is_some()
    }

    /// Begins a stroke. Tells whether that has painted anything new.
    pub fn begin(&mut self, fleet: &mut Fleet, scene: &Scene, options: &Options) -> bool {
        let ground = scene.ground();
        let tiles = fleet.network().map().tiles_within(ground, options.ground_reach);
        let has_painted = paint(fleet, &tiles, options, false);
        self.stroke = Some(Stroke { last: ground, has_painted });
        has_painted
    }

    /// Goes on to where the mouse is now, without gaps however fast it moves.
    pub fn drag(&mut self, fleet: &mut Fleet, scene: &Scene, options: &Options) -> bool {
        let Some(Stroke { last, has_painted }) = self.stroke else { return false };
        let ground = scene.ground();
        if ground == last {
            return false;
        }
        let tiles = tiles_along(fleet.network().map(), last, ground, options.ground_reach);
        let is_new = paint(fleet, &tiles, options, has_painted);
        self.stroke = Some(Stroke { last: ground, has_painted: has_painted || is_new });
        is_new
    }

    pub fn end(&mut self) {
        self.stroke = None;
    }
}

fn paint(fleet: &mut Fleet, tiles: &[i32], options: &Options, continues: bool) -> bool {
    fleet.edit(|network| network.paint_ground(tiles, options.ground, continues))
}

/// The tiles that a brush covers on its way.
fn tiles_along(map: &Map, from: Vec2, to: Vec2, radius: f32) -> Vec<i32> {
    // Half a tile, or a quarter of the circle, leaves nothing out between two steps.
    let step = (TileGrid::TILE_SIZE / 2.0).max(radius / 4.0);
    let steps = ceil_to_int(from.distance(to) / step).max(1);
    let places = (0..=steps).map(|i| from.lerp(to, i as f32 / steps as f32));
    let mut tiles: Vec<i32> = places.flat_map(|place| map.tiles_within(place, radius)).collect();
    tiles.sort_unstable();
    tiles.dedup();
    tiles
}

pub fn preview(map: &Map, scene: &Scene, options: &Options, preview: &mut Preview) -> String {
    let (ground, reach) = (scene.ground(), options.ground_reach);
    if reach > 0.0 {
        preview.circle(scene, ground, reach, true);
    } else {
        let middle = map.middle_of(map.tile_at(ground));
        let half = Vec2::new(TileGrid::TILE_SIZE / 2.0, 0.0);
        let tile = TrackCurve::straight(middle - half, middle + half);
        preview.ribbon(vec![tile], Glow::Good, TileGrid::TILE_SIZE, 0.3);
    }
    format!("{}. Klepni nebo táhni, {{R}} vybere jiný povrch", options.ground.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_strokes_have_no_gaps() {
        let map = Map::of(1);
        let (from, to) = (Vec2::new(-90.0, -30.0), Vec2::new(70.0, 55.0));
        let tiles = tiles_along(&map, from, to, 0.0);
        for pair in tiles.windows(2) {
            assert!(pair[0] < pair[1], "each comes once");
        }
        // Every tile touches another one, so that the line holds together.
        let is_beside = |a: i32, b: i32| {
            let away = map.middle_of(a) - map.middle_of(b);
            a != b && away.abs().max_element() <= TileGrid::TILE_SIZE
        };
        assert!(tiles.iter().all(|tile| tiles.iter().any(|other| is_beside(*tile, *other))));
        assert!(tiles.contains(&map.tile_at(from)) && tiles.contains(&map.tile_at(to)));
        let wide = tiles_along(&map, from, to, 10.0);
        let middle = map.tiles_within(from.lerp(to, 0.4), 8.0);
        assert!(middle.iter().all(|tile| wide.contains(tile)));
    }
}
