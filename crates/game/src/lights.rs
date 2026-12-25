//! Lights of signals: what makes them glow, and what makes some of them flash.

use crate::paint::{Paint, Paints};
use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::winit::{UpdateMode, WinitSettings};
use std::time::Duration;

/// SŽ D1: about 54 and 108 flashes per minute, lit half the time.
const SLOW_HALF: f32 = 60.0 / 54.0 / 2.0;
const FAST_HALF: f32 = 60.0 / 108.0 / 2.0;
/// Metres within which a halo fades.
const FADES_WITHIN: f32 = 70.0;
/// How bright the lens of a flashing light is while it is dark.
const DARK: Color = Color::srgb(0.2, 0.2, 0.2);

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct HaloMaterial {
    #[uniform(0)]
    halo: Halo,
}

#[derive(ShaderType, Clone, Copy, Debug)]
struct Halo {
    strength: f32,
    fades_within: f32,
}

impl Default for HaloMaterial {
    fn default() -> Self {
        Self { halo: Halo { strength: 1.0, fades_within: FADES_WITHIN } }
    }
}

impl Material for HaloMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/halo.wesl".into()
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

/// How many lights flash now. While there are any, frames are drawn when they change.
#[derive(Resource, Default)]
pub struct Flashing {
    pub slow: usize,
    pub fast: usize,
}

pub struct LightsPlugin;

impl Plugin for LightsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "halo.wesl");
        app.add_plugins(MaterialPlugin::<HaloMaterial>::default())
            .init_resource::<Flashing>()
            .add_systems(PostUpdate, flash);
    }
}

fn flash(
    time: Res<Time<Real>>,
    flashing: Res<Flashing>,
    paints: Res<Paints>,
    mut lenses: ResMut<Assets<StandardMaterial>>,
    mut halos: ResMut<Assets<HaloMaterial>>,
    mut settings: ResMut<WinitSettings>,
    mut shown: Local<Option<[bool; 2]>>,
) {
    let now = time.elapsed_secs_f64();
    let is_lit = |half: f32| now / f64::from(half) % 2.0 < 1.0;
    let lit = [is_lit(SLOW_HALF), is_lit(FAST_HALF)];
    if *shown != Some(lit) {
        for (i, (lens, halo)) in
            [(Paint::SlowLens, Paint::SlowHalo), (Paint::FastLens, Paint::FastHalo)].into_iter().enumerate()
        {
            if shown.is_some_and(|shown| shown[i] == lit[i]) {
                continue;
            }
            if let Some(mut lens) = lenses.get_mut(&paints.own(lens)) {
                lens.base_color = if lit[i] { Color::WHITE } else { DARK };
            }
            if let Some(mut halo) = halos.get_mut(&paints.halo(halo)) {
                halo.halo.strength = f32::from(lit[i]);
            }
        }
        *shown = Some(lit);
    }

    let next = |half: f32| half - (now % f64::from(half)) as f32;
    let wait = match (flashing.slow > 0, flashing.fast > 0) {
        (_, true) => next(FAST_HALF),
        (true, false) => next(SLOW_HALF),
        (false, false) => crate::LONGEST_WAIT,
    };
    // Just after the change, not just before it.
    let wait = Duration::from_secs_f32(wait + 0.002);
    let settings = settings.bypass_change_detection();
    for mode in [&mut settings.focused_mode, &mut settings.unfocused_mode] {
        if let UpdateMode::Reactive { wait: until, .. } = mode {
            *until = wait;
        }
    }
}
