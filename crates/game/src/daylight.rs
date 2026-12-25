//! The light over the map, seen from above.

use bevy::prelude::*;
use std::f32::consts::PI;

const BACKGROUND: Color = Color::srgb(0.09, 0.12, 0.16);
pub const SKY: Color = Color::srgb(0.78, 0.86, 1.0);
pub const SUN: Color = Color::srgb(1.0, 0.96, 0.88);
// Fitted to pictures of the game when Godot drew it, where the sun had 1 and the sky 0.45.
// Bevy lets surfaces give back 1/π of the sun's light, and 0.45 of the sky's.
const SUN_STRENGTH: f32 = 0.98 * PI;
pub const SKY_STRENGTH: f32 = 0.96;

pub struct DaylightPlugin;

impl Plugin for DaylightPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(BACKGROUND))
            .insert_resource(GlobalAmbientLight { color: SKY, brightness: SKY_STRENGTH, ..default() })
            .add_systems(Startup, spawn);
    }
}

/// The light that throws shadows in films.
#[derive(Component)]
pub struct Sun;

fn spawn(mut commands: Commands) {
    let rotation = Quat::from_rotation_y(20f32.to_radians()) * Quat::from_rotation_x(-55f32.to_radians());
    commands.spawn((
        Name::new("Sun"),
        Sun,
        DirectionalLight { color: SUN, illuminance: SUN_STRENGTH, shadow_maps_enabled: false, ..default() },
        Transform::from_rotation(rotation),
    ));
}
