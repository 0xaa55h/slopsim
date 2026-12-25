//! The sign over a locomotive without power.

use crate::detail::Detail;
use crate::lettering::picture_in_colour;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::window::PrimaryWindow;

/// How wide and high it is, in pixels of the interface.
const SIZE: f32 = 40.0;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct WarningMaterial {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
    #[uniform(2)]
    scale: f32,
}

impl Material for WarningMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/vehicles/warning.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct WarningPlugin;

impl Plugin for WarningPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "warning.wesl");
        app.add_plugins(MaterialPlugin::<WarningMaterial>::default())
            .init_resource::<Warnings>()
            .add_systems(Update, fit_to_window);
    }
}

/// What all of these signs are made of.
#[derive(Resource)]
pub struct Warnings {
    mesh: Handle<Mesh>,
    material: Handle<WarningMaterial>,
}

impl FromWorld for Warnings {
    fn from_world(world: &mut World) -> Self {
        // Twice as sharp as it is on most screens.
        let picture = picture_in_colour(include_bytes!("../../../../assets/icons/no_power.svg"), 2 * SIZE as u32);
        let picture = world.resource_mut::<Assets<Image>>().add(picture);
        let material = WarningMaterial { picture, scale: 1.0 };
        let material = world.resource_mut::<Assets<WarningMaterial>>().add(material);
        // Its lower edge is at the place, so that it stays above the roof from any distance.
        let half = SIZE / 2.0;
        let corner = |x: f32, y: f32| ([x * half, y * SIZE, 0.0], [(x + 1.0) / 2.0, 1.0 - y]);
        let corners = [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)];
        let (positions, uvs): (Vec<_>, Vec<_>) = corners.map(|(x, y)| corner(x, y)).into_iter().unzip();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; positions.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        Self { mesh: world.resource_mut::<Assets<Mesh>>().add(mesh), material }
    }
}

impl Warnings {
    pub fn sign(&self, place: Vec3) -> impl Bundle {
        (
            Name::new("NoPower"),
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            Transform::from_translation(place),
            NoFrustumCulling,
            NotShadowCaster,
            Detail::from_above(),
        )
    }
}

fn fit_to_window(
    window: Single<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    warnings: Res<Warnings>,
    mut materials: ResMut<Assets<WarningMaterial>>,
) {
    let scale = window.scale_factor();
    if materials.get(&warnings.material).is_some_and(|material| material.scale != scale)
        && let Some(mut material) = materials.get_mut(&warnings.material)
    {
        material.scale = scale;
    }
}
