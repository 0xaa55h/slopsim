use glam::{IVec2, Vec3, ivec2, vec3};
use sim::tile_grid::TileGrid;

#[test]
fn places_have_tiles() {
    assert_eq!(TileGrid::world_to_tile(Vec3::ZERO), ivec2(512, 512), "origin tile");
    assert_eq!(TileGrid::world_to_tile(vec3(-0.1, 0.0, -0.1)), ivec2(511, 511), "negative coordinates floor");
    assert_eq!(TileGrid::tile_to_world(ivec2(512, 512)), vec3(2.0, 0.0, 2.0), "tile centre");
    for tile in [ivec2(0, 0), ivec2(1023, 1023), ivec2(3, 200)] {
        assert_eq!(TileGrid::world_to_tile(TileGrid::tile_to_world(tile)), tile, "round trip");
    }
    assert_eq!(TileGrid::snap_to_tile(vec3(0.5, 7.0, 3.9)), vec3(2.0, 7.0, 2.0), "snap keeps height");
}

#[test]
fn the_map_has_edges() {
    let is_inside = |x: f32, z: f32| TileGrid::is_inside(TileGrid::world_to_tile(vec3(x, 0.0, z)));
    assert!(is_inside(-2048.0, -2048.0), "low edge is inside");
    assert!(!is_inside(2048.0, 0.0), "high edge is outside");
    assert!(!is_inside(-2048.1, 0.0), "past low edge is outside");
}

#[test]
#[should_panic]
fn reading_outside_the_map_panics() {
    TileGrid::default().tile(IVec2::new(1024, 0));
}
