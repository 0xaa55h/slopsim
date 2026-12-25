//! What marks on the map are painted with: see-through colours that need no light.

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    /// Will be built, or taken away, by a click. It is seen through trees, which will go when it is built.
    Good,
    Bad,
    /// A line that something follows.
    Guide,
    /// Where a train will stand, seen through the roofs of platforms.
    Standing,
    /// The place the mouse has picked.
    Picked,
    /// Points at what is selected.
    Pointer,
    /// The ground of the selected station, and the line around it.
    Area,
    AreaBorder,
    /// The same of the others.
    OtherArea,
    OtherBorder,
}

impl Glow {
    const ALL: [(Self, Color, bool); 10] = [
        (Self::Good, Color::srgba(0.3, 1.0, 0.45, 0.65), true),
        (Self::Bad, Color::srgba(1.0, 0.25, 0.2, 0.65), true),
        (Self::Guide, Color::srgba(0.35, 0.75, 1.0, 0.9), false),
        (Self::Standing, Color::srgba(0.35, 0.75, 1.0, 0.7), true),
        (Self::Picked, Color::srgba(1.0, 0.85, 0.2, 0.8), false),
        (Self::Pointer, Color::srgba(0.35, 0.8, 1.0, 0.95), false),
        (Self::Area, Color::srgba(0.35, 0.75, 1.0, 0.2), false),
        (Self::AreaBorder, Color::srgba(0.35, 0.8, 1.0, 0.95), false),
        (Self::OtherArea, Color::srgba(0.95, 0.9, 0.75, 0.1), false),
        (Self::OtherBorder, Color::srgba(0.95, 0.9, 0.75, 0.6), false),
    ];

    pub fn of(is_good: bool) -> Self {
        if is_good { Self::Good } else { Self::Bad }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct GlowMaterial {
    #[uniform(0)]
    color: LinearRgba,
    #[uniform(1)]
    is_on_top: f32,
}

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://game/tools/glow.wesl".into()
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

pub struct GlowPlugin;

impl Plugin for GlowPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "glow.wesl");
        app.add_plugins(MaterialPlugin::<GlowMaterial>::default()).init_resource::<Glows>();
    }
}

#[derive(Resource)]
pub struct Glows([Handle<GlowMaterial>; Glow::ALL.len()]);

impl FromWorld for Glows {
    fn from_world(world: &mut World) -> Self {
        let mut materials = world.resource_mut::<Assets<GlowMaterial>>();
        Self(Glow::ALL.map(|(_, color, is_on_top)| {
            materials.add(GlowMaterial { color: color.into(), is_on_top: f32::from(is_on_top) })
        }))
    }
}

impl Glows {
    pub fn material(&self, glow: Glow) -> MeshMaterial3d<GlowMaterial> {
        MeshMaterial3d(self.0[glow as usize].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glows_are_in_order() {
        for (i, (glow, ..)) in Glow::ALL.iter().enumerate() {
            assert_eq!(*glow as usize, i);
        }
    }
}
