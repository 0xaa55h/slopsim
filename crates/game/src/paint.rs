//! Everything that models are painted with.

use crate::lettering::atlas;
use crate::lights::HaloMaterial;
use crate::model::Crowd;
use crate::repeated::{Places, RepeatedMaterial};
use crate::terrain::GRASS_TINT;
use crate::textures::{self, TextureKind};
use bevy::math::Affine2;
use bevy::prelude::*;

/// Leaves and grass on slopes shine a little in the sun. As Bevy lets the sky shine on them too, it
/// takes less than their true reflectance.
const OF_LEAVES: f32 = 0.35;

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
    /// Letters and logos from `lettering`, which light and shade do not change.
    Lettering,
    /// The same, in the light of what they are on.
    Marking,
    Paving,
    Gravel,
    /// Grass where the ground is not flat.
    Turf,
    /// Lights that flash. Those that are simply lit are `Glowing`.
    SlowLens,
    FastLens,
    /// Glows around lights, see `lights`.
    Halo,
    SlowHalo,
    FastHalo,
}

impl Paint {
    pub fn is_halo(self) -> bool {
        matches!(self, Self::Halo | Self::SlowHalo | Self::FastHalo)
    }

    /// Written on something, so that it can only be made out from nearby.
    pub fn is_writing(self) -> bool {
        matches!(self, Self::Lettering | Self::Marking)
    }
}

#[derive(Resource)]
pub struct Paints {
    own: Vec<Handle<StandardMaterial>>,
    repeated: Vec<Handle<RepeatedMaterial>>,
    /// Painted ones of crowds, by the crowd's number.
    crowds: [Handle<RepeatedMaterial>; Crowd::ALL.len()],
    halos: [Handle<HaloMaterial>; 3],
}

impl Paints {
    /// For a mesh that is drawn where it was built.
    pub fn own(&self, paint: Paint) -> Handle<StandardMaterial> {
        self.own[paint as usize].clone()
    }

    pub fn halo(&self, paint: Paint) -> Handle<HaloMaterial> {
        self.halos[paint as usize - Paint::Halo as usize].clone()
    }

    /// For a mesh made of copies whose places are in [`Places`]. Outside of what is built,
    /// everything has colours of its own.
    pub fn repeated(&self, paint: Paint, crowd: Crowd) -> Handle<RepeatedMaterial> {
        if crowd == Crowd::Built { self.repeated[paint as usize].clone() } else { self.crowds[crowd as usize].clone() }
    }
}

impl FromWorld for Paints {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut texture = |png: &[u8], kind| images.add(textures::load(png, kind));
        let ballast = texture(include_bytes!("../../../assets/textures/ballast.png"), TextureKind::Colors);
        let ballast_normals =
            texture(include_bytes!("../../../assets/textures/ballast_normal.png"), TextureKind::Normals);
        let concrete = texture(include_bytes!("../../../assets/textures/concrete.png"), TextureKind::Colors);
        let rust = texture(include_bytes!("../../../assets/textures/rust.png"), TextureKind::Colors);
        let wood = texture(include_bytes!("../../../assets/textures/sleeper_wood.png"), TextureKind::Colors);
        let paving = texture(include_bytes!("../../../assets/textures/paving.png"), TextureKind::Colors);
        let gravel = texture(include_bytes!("../../../assets/textures/gravel.png"), TextureKind::Colors);
        let grass = texture(include_bytes!("../../../assets/textures/grass.png"), TextureKind::Colors);
        let letters = images.add(atlas().image());

        // Without a sky to mirror there is no shine on anything but polished steel.
        let plain = |color: Color, roughness: f32| StandardMaterial {
            base_color: color,
            perceptual_roughness: roughness,
            reflectance: 0.0,
            ..default()
        };
        // A picture covers so many metres of width, and is so many times wider than high.
        let textured = |picture: &Handle<Image>, metres: f32, shape: f32| StandardMaterial {
            base_color_texture: Some(picture.clone()),
            uv_transform: Affine2::from_scale(Vec2::new(1.0, shape) / metres),
            ..plain(Color::WHITE, 1.0)
        };
        let written = StandardMaterial {
            base_color_texture: Some(letters),
            alpha_mode: AlphaMode::Blend,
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
            (Paint::Running, StandardMaterial { reflectance: 0.5, ..plain(Color::srgb(0.60, 0.61, 0.62), 0.35) }),
            (Paint::Balise, plain(Color::srgb(0.95, 0.78, 0.10), 1.0)),
            (Paint::FarSleepers, plain(Color::srgb_u8(0x75, 0x70, 0x6a), 1.0)),
            (Paint::Wire, plain(Color::srgb(0.16, 0.17, 0.18), 1.0)),
            (Paint::Lettering, StandardMaterial { unlit: true, ..written.clone() }),
            (Paint::Marking, written),
            (Paint::Paving, textured(&paving, 1.6, 1.0)),
            (Paint::Gravel, textured(&gravel, 4.0, 1.0)),
            (
                Paint::Turf,
                StandardMaterial {
                    base_color: GRASS_TINT,
                    cull_mode: None,
                    double_sided: true,
                    reflectance: OF_LEAVES,
                    ..textured(&grass, 4.0, 1.0)
                },
            ),
            (Paint::SlowLens, StandardMaterial { unlit: true, ..default() }),
            (Paint::FastLens, StandardMaterial { unlit: true, ..default() }),
        ];
        for (i, (paint, _)) in materials.iter().enumerate() {
            assert_eq!(*paint as usize, i, "{paint:?} is out of order");
        }
        let places = world.resource::<Places>();
        let extensions = Crowd::ALL.map(|crowd| places.material_part(crowd));
        let grown = StandardMaterial { reflectance: OF_LEAVES, ..materials[Paint::Painted as usize].1.clone() };
        let mut assets = world.resource_mut::<Assets<RepeatedMaterial>>();
        let repeated = materials
            .iter()
            .map(|(_, base)| assets.add(RepeatedMaterial { base: base.clone(), extension: extensions[0].clone() }))
            .collect();
        let crowds = extensions.map(|extension| assets.add(RepeatedMaterial { base: grown.clone(), extension }));
        let mut assets = world.resource_mut::<Assets<HaloMaterial>>();
        let halos = [(); 3].map(|()| assets.add(HaloMaterial::default()));
        let mut assets = world.resource_mut::<Assets<StandardMaterial>>();
        let own = materials.into_iter().map(|(_, material)| assets.add(material)).collect();
        Self { own, repeated, crowds, halos }
    }
}
