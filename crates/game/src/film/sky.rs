//! The sky. The camera from above never sees it.

use super::stage::HORIZON;
use crate::daylight::SUN;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const TOP: Color = Color::srgb(0.25, 0.46, 0.74);
const GROUND: Color = Color::srgb(0.25, 0.33, 0.22);

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct SkyMaterial {
    #[uniform(0)]
    colors: SkyColors,
}

/// Linear, not sRGB.
#[derive(ShaderType, Clone, Copy, Debug)]
struct SkyColors {
    horizon: Vec4,
    top: Vec4,
    ground: Vec4,
    sun: Vec4,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/film/sky.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default()).init_resource::<Skies>();
    }
}

/// What the sky is made of.
#[derive(Resource)]
pub struct Skies {
    mesh: Handle<Mesh>,
    material: Handle<SkyMaterial>,
}

impl FromWorld for Skies {
    fn from_world(world: &mut World) -> Self {
        // One triangle that covers the whole screen.
        let corners = vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]];
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; corners.len()])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners);
        let [horizon, top, ground, sun] = [HORIZON, TOP, GROUND, SUN].map(|color| color.to_linear().to_vec4());
        let colors = SkyColors { horizon, top, ground, sun };
        Self {
            mesh: world.resource_mut::<Assets<Mesh>>().add(mesh),
            material: world.resource_mut::<Assets<SkyMaterial>>().add(SkyMaterial { colors }),
        }
    }
}

impl Skies {
    pub fn sky(&self) -> impl Bundle {
        (
            Name::new("Sky"),
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            NoFrustumCulling,
            NotShadowCaster,
        )
    }
}
