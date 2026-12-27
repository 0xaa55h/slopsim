//! Flat ground. Mirrors a [`TileGrid`] into a texture that the ground shader reads.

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
    pub is_grid_visible: bool,
    has_new_tiles: bool,
}

impl Terrain {
    pub fn grid(&self) -> &TileGrid {
        &self.grid
    }

    pub fn set_tile(&mut self, tile: IVec2, ground: GroundType) {
        self.grid.set_tile(tile, ground);
        self.has_new_tiles = true;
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
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
            .init_resource::<Terrain>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (toggle_grid, resize, update).chain());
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
            tile_types: images.add(tile_image(&terrain.grid)),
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
        terrain.grid = TileGrid::new(railway.map().tiles);
        terrain.has_new_tiles = true;
        let _ = meshes.insert(&handle.mesh, plane(&terrain.grid));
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
    if !terrain.is_changed() || terrain.is_added() {
        return;
    }
    let Some(mut material) = materials.get_mut(&handle.material) else { return };
    material.extension.settings.show_grid = terrain.is_grid_visible.into();
    if terrain.has_new_tiles {
        material.extension.settings.map_tiles = terrain.grid.size();
        material.extension.tile_types = images.add(tile_image(&terrain.grid));
        terrain.bypass_change_detection().has_new_tiles = false;
    }
}

fn tile_image(grid: &TileGrid) -> Image {
    let size = grid.size() as u32;
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        shader_tiles(&grid.to_bytes(), size as usize),
        TextureFormat::R8Uint,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Marks the tiles that have another type beside them.
fn shader_tiles(types: &[u8], size: usize) -> Vec<u8> {
    // Without any borders there is nothing to mark.
    if types.iter().all(|kind| *kind == types[0]) {
        return types.to_vec();
    }
    let around = |at: usize| at.saturating_sub(1)..=(at + 1).min(size - 1);
    let mut tiles = Vec::with_capacity(types.len());
    for y in 0..size {
        for x in 0..size {
            let own = types[y * size + x];
            let is_border = around(y).any(|y| around(x).any(|x| types[y * size + x] != own));
            tiles.push(if is_border { own | BORDER_FLAG } else { own });
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_around_another_type_are_borders() {
        let mut types = vec![0; 25];
        types[12] = 2;
        #[rustfmt::skip]
        let expected = vec![
            0, 0, 0, 0, 0,
            0, 4, 4, 4, 0,
            0, 4, 6, 4, 0,
            0, 4, 4, 4, 0,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(shader_tiles(&types, 5), expected);
    }
}
