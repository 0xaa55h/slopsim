//! Everything that models are painted with.

use crate::repeated::{Places, RepeatedMaterial};
use crate::textures::{self, TextureKind};
use bevy::math::Affine2;
use bevy::prelude::*;

/// Names a material. A variant's number is its place in [`Paints`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Paint {
    /// Colours come from the vertices.
    Painted,
    /// The same, but light and shade do not matter.
    Glowing,
    Ballast,
    /// Concrete of large surfaces.
    Slab,
    /// Concrete of small things.
    Concrete,
    Rust,
    SleeperWood,
    /// Where wheels run.
    Running,
    Balise,
    /// Stands for sleepers too far away to be told apart.
    FarSleepers,
    Wire,
}

#[derive(Resource)]
pub struct Paints {
    own: Vec<Handle<StandardMaterial>>,
    repeated: Vec<Handle<RepeatedMaterial>>,
}

impl Paints {
    /// For a mesh that is drawn where it was built.
    pub fn own(&self, paint: Paint) -> Handle<StandardMaterial> {
        self.own[paint as usize].clone()
    }

    /// For a mesh made of copies whose places are in [`Places`].
    pub fn repeated(&self, paint: Paint) -> Handle<RepeatedMaterial> {
        self.repeated[paint as usize].clone()
    }
}

impl FromWorld for Paints {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut texture = |png: &[u8], kind| images.add(textures::load(png, kind));
        let ballast = texture(include_bytes!("../../../textures/ballast.png"), TextureKind::Colors);
        let ballast_normals = texture(include_bytes!("../../../textures/ballast_normal.png"), TextureKind::Normals);
        let concrete = texture(include_bytes!("../../../textures/concrete.png"), TextureKind::Colors);
        let rust = texture(include_bytes!("../../../textures/rust.png"), TextureKind::Colors);
        let wood = texture(include_bytes!("../../../textures/sleeper_wood.png"), TextureKind::Colors);

        let plain = |color: Color, roughness: f32| StandardMaterial {
            base_color: color,
            perceptual_roughness: roughness,
            ..default()
        };
        // A picture covers so many metres of width, and is so many times wider than high.
        let textured = |picture: &Handle<Image>, metres: f32, shape: f32| StandardMaterial {
            base_color_texture: Some(picture.clone()),
            uv_transform: Affine2::from_scale(Vec2::new(1.0, shape) / metres),
            ..plain(Color::WHITE, 1.0)
        };
        let materials = [
            (Paint::Painted, plain(Color::WHITE, 0.8)),
            (Paint::Glowing, StandardMaterial { unlit: true, ..default() }),
            (
                Paint::Ballast,
                StandardMaterial { normal_map_texture: Some(ballast_normals), ..textured(&ballast, 2.2, 1.0) },
            ),
            (Paint::Slab, textured(&concrete, 4.0, 1.0)),
            (Paint::Concrete, textured(&concrete, 1.3, 1.0)),
            (Paint::Rust, textured(&rust, 0.6, 1.0)),
            (Paint::SleeperWood, textured(&wood, 1.3, 4.0)),
            // Not truly metallic, as the view from above has no sky to mirror.
            (Paint::Running, plain(Color::srgb(0.60, 0.61, 0.62), 0.35)),
            (Paint::Balise, plain(Color::srgb(0.95, 0.78, 0.10), 1.0)),
            (Paint::FarSleepers, plain(Color::srgb_u8(0x75, 0x70, 0x6a), 1.0)),
            (Paint::Wire, plain(Color::srgb(0.16, 0.17, 0.18), 1.0)),
        ];
        for (i, (paint, _)) in materials.iter().enumerate() {
            assert_eq!(*paint as usize, i, "{paint:?} is out of order");
        }
        let extension = world.resource::<Places>().material_part();
        let mut assets = world.resource_mut::<Assets<RepeatedMaterial>>();
        let repeated = materials
            .iter()
            .map(|(_, base)| assets.add(RepeatedMaterial { base: base.clone(), extension: extension.clone() }))
            .collect();
        let mut assets = world.resource_mut::<Assets<StandardMaterial>>();
        let own = materials.into_iter().map(|(_, material)| assets.add(material)).collect();
        Self { own, repeated }
    }
}
