//! Plays a saved game whose file is given, or begins with the main menu.

use bevy::prelude::*;
use game::GamePlugin;
use game::camera_rig::CameraRig;
use game::railway::Railway;
use game::scenarios::SCENARIOS;
use game::settings::SettingsFile;
use game::ui::{Interface, Menu};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut app = App::new();
    if let Some(path) = std::env::args_os().nth(1) {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                return ExitCode::FAILURE;
            }
        };
        match Railway::read(&text) {
            Ok((railway, view)) => {
                app.insert_resource(railway).add_systems(
                    Startup,
                    move |rig: Single<&mut CameraRig>, railway: Res<Railway>| {
                        rig.into_inner().enter(railway.map(), view)
                    },
                );
            }
            Err(error) => {
                eprintln!("{}: {error:?}", path.display());
                return ExitCode::FAILURE;
            }
        }
    }
    if app.world().get_resource::<Railway>().is_none() {
        // Something to look at behind the menu.
        let (railway, view) = SCENARIOS[0].begin();
        app.insert_resource(railway);
        let mut interface = Interface::default();
        interface.menu = Some(Menu::new(None));
        app.insert_resource(interface);
        app.add_systems(Startup, move |rig: Single<&mut CameraRig>, railway: Res<Railway>| {
            rig.into_inner().enter(railway.map(), view)
        });
    }
    let file = SettingsFile::default();
    app.insert_resource(file.read()).insert_resource(file);
    app.add_plugins(GamePlugin::default()).run();
    ExitCode::SUCCESS
}
