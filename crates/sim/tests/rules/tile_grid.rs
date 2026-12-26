use glam::{IVec2, Vec3, ivec2, vec3};
use sim::tile_grid::TileGrid;

#[test]
fn places_have_tiles() {
    let grid = TileGrid::default();
    assert_eq!(grid.world_to_tile(Vec3::ZERO), ivec2(512, 512), "origin tile");
    assert_eq!(grid.world_to_tile(vec3(-0.1, 0.0, -0.1)), ivec2(511, 511), "negative coordinates floor");
    assert_eq!(grid.tile_to_world(ivec2(512, 512)), vec3(2.0, 0.0, 2.0), "tile centre");
    for tile in [ivec2(0, 0), ivec2(1023, 1023), ivec2(3, 200)] {
        assert_eq!(grid.world_to_tile(grid.tile_to_world(tile)), tile, "round trip");
    }
    assert_eq!(TileGrid::snap_to_tile(vec3(0.5, 7.0, 3.9)), vec3(2.0, 7.0, 2.0), "snap keeps height");
}

#[test]
fn the_map_has_edges() {
    let grid = TileGrid::default();
    let is_inside = |x: f32, z: f32| grid.is_inside(grid.world_to_tile(vec3(x, 0.0, z)));
    assert!(is_inside(-2048.0, -2048.0), "low edge is inside");
    assert!(!is_inside(2048.0, 0.0), "high edge is outside");
    assert!(!is_inside(-2048.1, 0.0), "past low edge is outside");
    let wide = TileGrid::new(2048);
    assert!(wide.is_inside(wide.world_to_tile(vec3(4095.0, 0.0, -4096.0))), "a larger map reaches further");
}

#[test]
#[should_panic]
fn reading_outside_the_map_panics() {
    TileGrid::default().tile(IVec2::new(1024, 0));
}
