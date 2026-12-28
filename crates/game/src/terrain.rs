//! Flat ground. Mirrors what the player has painted into a [`TileGrid`] and a texture that the ground shader reads.

use crate::keys::Action;
use crate::railway::Railway;
use crate::settings::Settings;
use crate::textures::{self, TextureKind};
use crate::ui::Interface;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy_egui::input::EguiWantsInput;
use imbl::OrdMap;
use imbl::ordmap::DiffItem;
use sim::map::Map;
use sim::tile_grid::{GroundType, TileGrid};

/// The texture is a little bright for a whole map of it.
pub const GRASS_TINT: Color = Color::srgb(0.76, 0.80, 0.74);

/// Graphics cards place textures on huge triangles too coarsely: seen from a camera low above
/// them, the ground would jump by centimetres with every frame.
const PIECES: u32 = 64;
/// Tells the shader that a tile touches another type, so a border has to be drawn there.
const BORDER_FLAG: u8 = 4;

type GroundMaterial = ExtendedMaterial<StandardMaterial, Ground>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct Ground {
    #[uniform(100)]
    settings: GroundSettings,
    #[texture(101, sample_type = "u_int")]
    tile_types: Handle<Image>,
    #[texture(102)]
    #[sampler(105)]
    grass: Handle<Image>,
    #[texture(103)]
    dirt: Handle<Image>,
    #[texture(104)]
    rock: Handle<Image>,
}

#[derive(ShaderType, Clone, Copy, Debug)]
struct GroundSettings {
    grass_tint: Vec3,
    show_grid: u32,
    map_tiles: i32,
    tile_size: f32,
}

impl MaterialExtension for Ground {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/ground.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// What lies on the ground, and whether the lines between tiles are shown.
#[derive(Resource, Default)]
pub struct Terrain {
    grid: TileGrid,
    /// What was painted when the grid was brought up to date.
    painted: OrdMap<i32, GroundType>,
    /// The tiles as the shader reads them.
    marks: Vec<u8>,
    pub is_grid_visible: bool,
    has_new_tiles: bool,
}

impl Terrain {
    pub fn grid(&self) -> &TileGrid {
        &self.grid
    }

    /// Begins with grass everywhere.
    fn clear(&mut self, size: i32) {
        self.grid = TileGrid::new(size);
        self.painted = OrdMap::new();
        self.marks = vec![GroundType::Grass as u8; (size * size) as usize];
        self.has_new_tiles = true;
    }

    /// Paints the tiles that are not as they should be. A map has millions of them, so all others are left alone.
    fn paint(&mut self, painted: &OrdMap<i32, GroundType>) {
        let size = self.grid.size();
        let changed = tiles_changed(&self.painted, painted);
        let changed: Vec<IVec2> = changed.into_iter().map(|tile| IVec2::new(tile % size, tile / size)).collect();
        for tile in &changed {
            let kind = painted.get(&(tile.y * size + tile.x)).copied().unwrap_or_default();
            self.grid.set_tile(*tile, kind);
        }
        for tile in changed.iter().flat_map(|tile| around(*tile)).filter(|tile| self.grid.is_inside(*tile)) {
            self.marks[(tile.y * size + tile.x) as usize] = mark_of(&self.grid, tile);
        }
        self.has_new_tiles |= !changed.is_empty();
        self.painted = painted.clone();
    }
}

#[derive(Resource)]
struct GroundHandle {
    material: Handle<GroundMaterial>,
    mesh: Handle<Mesh>,
}

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ground.wesl");
        let mut terrain = Terrain::default();
        terrain.clear(Map::TILES);
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .insert_resource(terrain)
            .add_systems(Startup, spawn)
            .add_systems(Update, (toggle_grid, resize, paint, update).chain());
    }
}

fn spawn(
    mut commands: Commands,
    terrain: Res<Terrain>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let mut texture = |png: &[u8]| images.add(textures::load(png, TextureKind::Colors));
    let grass = texture(include_bytes!("../../../assets/textures/grass.png"));
    let dirt = texture(include_bytes!("../../../assets/textures/dirt.png"));
    let rock = texture(include_bytes!("../../../assets/textures/rock.png"));
    let material = materials.add(GroundMaterial {
        // Grass does not shine.
        base: StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, ..default() },
        extension: Ground {
            settings: GroundSettings {
                grass_tint: GRASS_TINT.to_linear().to_vec3(),
                show_grid: terrain.is_grid_visible.into(),
                map_tiles: terrain.grid.size(),
                tile_size: TileGrid::TILE_SIZE,
            },
            tile_types: images.add(tile_image(&terrain)),
            grass,
            dirt,
            rock,
        },
    });
    let mesh = meshes.add(plane(&terrain.grid));
    commands.insert_resource(GroundHandle { material: material.clone(), mesh: mesh.clone() });
    commands.spawn((Name::new("Ground"), Mesh3d(mesh), MeshMaterial3d(material), NotShadowCaster));
}

fn plane(grid: &TileGrid) -> Mesh {
    let size = grid.size() as f32 * TileGrid::TILE_SIZE;
    Plane3d::default().mesh().size(size, size).subdivisions(PIECES - 1).build()
}

/// Another game may be played on a map of another size.
fn resize(
    railway: Res<Railway>,
    mut terrain: ResMut<Terrain>,
    handle: Res<GroundHandle>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if terrain.grid.size() != railway.map().tiles {
        terrain.clear(railway.map().tiles);
        let _ = meshes.insert(&handle.mesh, plane(&terrain.grid));
    }
}

/// Lets the ground follow what the player paints, takes back or loads.
fn paint(railway: Res<Railway>, mut terrain: ResMut<Terrain>) {
    let painted = railway.network().ground();
    if railway.is_changed() && !painted.ptr_eq(&terrain.painted) {
        terrain.paint(painted);
    }
}

fn toggle_grid(
    keys: Res<ButtonInput<KeyCode>>,
    interface: Res<EguiWantsInput>,
    windows: Res<Interface>,
    settings: Res<Settings>,
    mut terrain: ResMut<Terrain>,
) {
    if settings.keys.is_tapped(Action::ShowGrid, &keys) && !interface.wants_keyboard_input() && windows.menu.is_none() {
        terrain.is_grid_visible = !terrain.is_grid_visible;
    }
}

/// Sends changes on once per frame, however many tiles changed.
fn update(
    mut terrain: ResMut<Terrain>,
    handle: Res<GroundHandle>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !terrain.is_changed() {
        return;
    }
    let Some(mut material) = materials.get_mut(&handle.material) else { return };
    material.extension.settings.show_grid = terrain.is_grid_visible.into();
    if terrain.has_new_tiles {
        material.extension.settings.map_tiles = terrain.grid.size();
        material.extension.tile_types = images.add(tile_image(&terrain));
        terrain.bypass_change_detection().has_new_tiles = false;
    }
}

fn tile_image(terrain: &Terrain) -> Image {
    let size = terrain.grid.size() as u32;
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        terrain.marks.clone(),
        TextureFormat::R8Uint,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// The numbers of the tiles that are not painted as they were before.
pub fn tiles_changed(before: &OrdMap<i32, GroundType>, now: &OrdMap<i32, GroundType>) -> Vec<i32> {
    let tile_of = |change| match change {
        DiffItem::Add(tile, _) | DiffItem::Remove(tile, _) | DiffItem::Update { new: (tile, _), .. } => *tile,
    };
    before.diff(now).map(tile_of).collect()
}

/// A tile and those that touch it, even at a corner.
fn around(tile: IVec2) -> impl Iterator<Item = IVec2> {
    (-1..=1).flat_map(move |y| (-1..=1).map(move |x| tile + IVec2::new(x, y)))
}

/// The type of a tile, and whether there is another type beside it.
fn mark_of(grid: &TileGrid, tile: IVec2) -> u8 {
    let own = grid.tile(tile);
    let is_border = around(tile).any(|other| grid.is_inside(other) && grid.tile(other) != own);
    own as u8 | if is_border { BORDER_FLAG } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terrain(size: i32) -> Terrain {
        let mut terrain = Terrain::default();
        terrain.clear(size);
        terrain
    }

    #[test]
    fn tiles_around_another_type_are_borders() {
        let mut terrain = terrain(5);
        terrain.paint(&OrdMap::unit(12, GroundType::Rock));
        #[rustfmt::skip]
        let expected = vec![
            0, 0, 0, 0, 0,
            0, 4, 4, 4, 0,
            0, 4, 6, 4, 0,
            0, 4, 4, 4, 0,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(terrain.marks, expected);
        terrain.paint(&OrdMap::new());
        assert_eq!(terrain.marks, [0; 25], "undone");
    }

    #[test]
    fn changes_leave_the_same_marks_as_a_new_start() {
        let mut terrain = terrain(16);
        let mut random = sim::random::SeededRandom::new(7);
        let mut painted = OrdMap::new();
        for _ in 0..60 {
            for _ in 0..9 {
                let tile = (random.sample() * 256.0) as i32;
                match (random.sample() * 3.0) as i32 {
                    0 => painted.remove(&tile),
                    1 => painted.insert(tile, GroundType::Dirt),
                    _ => painted.insert(tile, GroundType::Rock),
                };
            }
            terrain.paint(&painted);
            let mut anew = self::terrain(16);
            anew.paint(&painted);
            assert_eq!(terrain.marks, anew.marks);
        }
    }
}
