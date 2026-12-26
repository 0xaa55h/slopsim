//! What the player has chosen for every game, and the file it is kept in.

use crate::camera_rig::CameraRig;
use crate::keys::Keys;
use crate::saves::home_of_data;
use bevy::light::DirectionalLightShadowMap;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw, WindowMode};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Pixels along each side of the pictures the sun takes of what throws shadows.
const SHADOW_PIXELS: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shadows {
    None,
    #[default]
    Usual,
    Fine,
}

#[derive(Resource, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    /// In percent, like the next one.
    pub volume: u32,
    /// How much a stop is felt in films.
    pub jolt: u32,
    pub is_fullscreen: bool,
    /// Edges are smooth.
    pub is_smooth: bool,
    /// In films.
    pub shadows: Shadows,
    pub keys: Keys,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 100,
            jolt: 100,
            is_fullscreen: false,
            is_smooth: true,
            shadows: Shadows::Usual,
            keys: Keys::default(),
        }
    }
}

impl Settings {
    /// What the sound is multiplied by. Ears hear a quarter of the power as about half as loud.
    pub fn loudness(&self) -> f32 {
        (self.volume.min(100) as f32 / 100.0).powi(2)
    }

    /// What a jolt is multiplied by.
    pub fn jolt(&self) -> f32 {
        self.jolt.min(300) as f32 / 100.0
    }

    fn msaa(&self) -> Msaa {
        if self.is_smooth { Msaa::Sample4 } else { Msaa::Off }
    }
}

/// The file the settings are kept in. Without it they are forgotten at the end.
#[derive(Resource, Clone, Debug)]
pub struct SettingsFile(PathBuf);

impl Default for SettingsFile {
    fn default() -> Self {
        Self::at(home_of_data().join("slopsim").join("settings.json"))
    }
}

impl SettingsFile {
    pub fn at(path: PathBuf) -> Self {
        Self(path)
    }

    /// The usual settings if there is no such file, or if it cannot be read.
    pub fn read(&self) -> Settings {
        let text = match fs::read_to_string(&self.0) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    warn!("{}: {error}", self.0.display());
                }
                return Settings::default();
            }
        };
        serde_json::from_str(&text).unwrap_or_else(|error| {
            warn!("{}: {error}", self.0.display());
            Settings::default()
        })
    }

    fn write(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(self.0.parent().unwrap_or(Path::new(".")))?;
        // Whole or not at all.
        let unfinished = self.0.with_extension("json.new");
        fs::write(&unfinished, serde_json::to_string_pretty(settings)?)?;
        fs::rename(unfinished, &self.0)
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .insert_resource(DirectionalLightShadowMap { size: SHADOW_PIXELS })
            .add_systems(PreUpdate, (apply, keep).run_if(resource_changed::<Settings>));
    }
}

fn apply(
    settings: Res<Settings>,
    mut shadows: ResMut<DirectionalLightShadowMap>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    mut camera: Query<&mut Msaa, With<CameraRig>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let size = if settings.shadows == Shadows::Fine { 2 * SHADOW_PIXELS } else { SHADOW_PIXELS };
    if shadows.size != size {
        shadows.size = size;
    }
    for mut window in &mut window {
        let is_fullscreen = window.mode != WindowMode::Windowed;
        if is_fullscreen != settings.is_fullscreen {
            window.mode = if settings.is_fullscreen {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
    }
    for mut msaa in &mut camera {
        msaa.set_if_neq(settings.msaa());
    }
    redraw.write(RequestRedraw);
}

fn keep(settings: Res<Settings>, file: Option<Res<SettingsFile>>) {
    // It has just been read.
    if settings.is_added() {
        return;
    }
    if let Some(file) = file
        && let Err(error) = file.write(&settings)
    {
        warn!("{}: {error}", file.0.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_kept() {
        let folder = std::env::temp_dir().join(format!("slopsim-settings-{}", std::process::id()));
        let file = SettingsFile::at(folder.join("deep").join("settings.json"));
        assert_eq!(file.read(), Settings::default(), "there is no file yet");
        let mut settings = Settings { volume: 25, jolt: 0, is_smooth: false, ..Settings::default() };
        settings.shadows = Shadows::Fine;
        file.write(&settings).unwrap();
        assert_eq!(file.read(), settings);
        fs::write(&file.0, r#"{"Volume": 50, "Unknown": 3}"#).unwrap();
        assert_eq!(file.read(), Settings { volume: 50, ..Settings::default() }, "what is missing is as usual");
        fs::write(&file.0, "not settings").unwrap();
        assert_eq!(file.read(), Settings::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_changes_with_the_usual_ones() {
        let settings = Settings::default();
        assert_eq!((settings.loudness(), settings.jolt(), settings.msaa()), (1.0, 1.0, Msaa::Sample4));
        assert_eq!(Settings { volume: 0, ..settings }.loudness(), 0.0);
    }
}
