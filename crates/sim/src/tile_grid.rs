use crate::math::floor_to_int;
use glam::{IVec2, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum GroundType {
    #[default]
    Grass,
    Dirt,
    Rock,
}

/// Ground type per tile, plus conversion between world metres and tiles.
/// Tiles describe the ground only. Anything placed on it uses world positions,
/// and may call [`TileGrid::snap_to_tile`] if it wants to align.
pub struct TileGrid {
    tiles: Vec<GroundType>,
}

impl Default for TileGrid {
    fn default() -> Self {
        Self { tiles: vec![GroundType::Grass; (Self::SIZE * Self::SIZE) as usize] }
    }
}

impl TileGrid {
    pub const SIZE: i32 = 1024;
    pub const TILE_SIZE: f32 = 4.0;
    pub const WORLD_SIZE: f32 = Self::SIZE as f32 * Self::TILE_SIZE;
    pub const HALF_WORLD_SIZE: f32 = Self::WORLD_SIZE / 2.0;

    pub fn is_inside(tile: IVec2) -> bool {
        tile.x >= 0 && tile.y >= 0 && tile.x < Self::SIZE && tile.y < Self::SIZE
    }

    /// May return a tile outside the map; check with [`TileGrid::is_inside`].
    pub fn world_to_tile(world: Vec3) -> IVec2 {
        IVec2::new(
            floor_to_int((world.x + Self::HALF_WORLD_SIZE) / Self::TILE_SIZE),
            floor_to_int((world.z + Self::HALF_WORLD_SIZE) / Self::TILE_SIZE),
        )
    }

    /// Centre of the tile, at ground height.
    pub fn tile_to_world(tile: IVec2) -> Vec3 {
        let metres = |tile: i32| (tile as f32 + 0.5) * Self::TILE_SIZE - Self::HALF_WORLD_SIZE;
        Vec3::new(metres(tile.x), 0.0, metres(tile.y))
    }

    /// Moves a position to its tile's centre, keeping its height.
    pub fn snap_to_tile(world: Vec3) -> Vec3 {
        Vec3 { y: world.y, ..Self::tile_to_world(Self::world_to_tile(world)) }
    }

    pub fn tile(&self, tile: IVec2) -> GroundType {
        self.tiles[Self::index_of(tile)]
    }

    pub fn set_tile(&mut self, tile: IVec2, ground: GroundType) {
        self.tiles[Self::index_of(tile)] = ground;
    }

    /// One byte per tile, row by row.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.tiles.iter().map(|tile| *tile as u8).collect()
    }

    fn index_of(tile: IVec2) -> usize {
        assert!(Self::is_inside(tile), "Tile {tile} is outside the map.");
        (tile.y * Self::SIZE + tile.x) as usize
    }
}
