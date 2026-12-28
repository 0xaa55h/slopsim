use crate::map::Map;
use crate::math::floor_to_int;
use glam::{IVec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum GroundType {
    #[default]
    Grass,
    Dirt,
    Rock,
}

impl GroundType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Grass => "Tráva",
            Self::Dirt => "Hlína",
            Self::Rock => "Skála",
        }
    }

    /// Goes through all of them.
    pub fn next(self) -> Self {
        match self {
            Self::Grass => Self::Dirt,
            Self::Dirt => Self::Rock,
            Self::Rock => Self::Grass,
        }
    }
}

/// Ground type per tile, plus conversion between world metres and tiles.
/// Tiles describe the ground only. Anything placed on it uses world positions,
/// and may call [`TileGrid::snap_to_tile`] if it wants to align.
pub struct TileGrid {
    /// Along each of its sides.
    size: i32,
    tiles: Vec<GroundType>,
}

impl Default for TileGrid {
    fn default() -> Self {
        Self::new(Map::TILES)
    }
}

impl TileGrid {
    pub const TILE_SIZE: f32 = 4.0;

    /// Of grass, with so many tiles along each side.
    pub fn new(size: i32) -> Self {
        Self { size, tiles: vec![GroundType::Grass; (size * size) as usize] }
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    /// Metres from the middle of the map to its edges.
    fn half_size(&self) -> f32 {
        self.size as f32 * Self::TILE_SIZE / 2.0
    }

    pub fn is_inside(&self, tile: IVec2) -> bool {
        tile.x >= 0 && tile.y >= 0 && tile.x < self.size && tile.y < self.size
    }

    /// May return a tile outside the map; check with [`TileGrid::is_inside`].
    pub fn world_to_tile(&self, world: Vec3) -> IVec2 {
        IVec2::new(
            floor_to_int((world.x + self.half_size()) / Self::TILE_SIZE),
            floor_to_int((world.z + self.half_size()) / Self::TILE_SIZE),
        )
    }

    /// Centre of the tile, at ground height.
    pub fn tile_to_world(&self, tile: IVec2) -> Vec3 {
        let metres = |tile: i32| (tile as f32 + 0.5) * Self::TILE_SIZE - self.half_size();
        Vec3::new(metres(tile.x), 0.0, metres(tile.y))
    }

    /// Moves a position to its tile's centre, keeping its height.
    pub fn snap_to_tile(world: Vec3) -> Vec3 {
        let centre = |metres: f32| ((metres / Self::TILE_SIZE).floor() + 0.5) * Self::TILE_SIZE;
        Vec3::new(centre(world.x), world.y, centre(world.z))
    }

    pub fn tile(&self, tile: IVec2) -> GroundType {
        self.tiles[self.index_of(tile)]
    }

    pub fn set_tile(&mut self, tile: IVec2, ground: GroundType) {
        let at = self.index_of(tile);
        self.tiles[at] = ground;
    }

    fn index_of(&self, tile: IVec2) -> usize {
        assert!(self.is_inside(tile), "Tile {tile} is outside the map.");
        (tile.y * self.size + tile.x) as usize
    }
}
