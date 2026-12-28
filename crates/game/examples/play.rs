//! Plays the game the way demos of the C# version did, and takes the same pictures:
//! cargo run --example play -- /some/folder [names of plays]

#[allow(dead_code, reason = "each example uses other parts of it")]
mod common;
mod plays;

use common::player::play;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::Ordering;

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().map(PathBuf::from).expect("a folder for the pictures");
    let wanted: Vec<_> = arguments.collect();
    // Tall, so that clicks pass between the windows.
    let height = if wanted.first().is_some_and(|play| play == "checks") { 1152 } else { 648 };
    // The smallest window that the game allows.
    let (width, height) = if wanted.first().is_some_and(|play| play == "small") { (820, 500) } else { (1152, height) };
    let mut app = common::app(width, height);
    let (railway, steps) = match wanted.first().map(String::as_str) {
        None | Some("ui") => plays::interface(),
        Some("trip") => plays::trip(),
        Some("stop") => plays::stop(),
        Some("station") => plays::station(),
        Some("land") => plays::land(),
        Some("yard") => plays::yard(),
        Some("freight") => plays::freight(),
        Some("small") => plays::small(),
        Some("shunting") => plays::shunting(),
        Some("points") => plays::points(),
        Some("areas") => plays::areas(),
        Some("names") => plays::names(),
        Some("electric") => plays::electric(),
        Some("power") => plays::power(),
        Some("cabs") => plays::cabs(),
        Some("jihlava") => plays::jihlava(),
        Some("scenarios") => plays::scenarios(),
        Some("menu") => plays::checks::menu(folder.join("saves")),
        Some("checks") => plays::checks::play(folder.join("saves")),
        Some("timetables") => plays::checks::timetables(),
        Some("tunnels") => plays::checks::tunnels(),
        Some("graph") => plays::checks::graph(),
        Some("sound") => plays::sound(),
        Some(other) => panic!("there is no play called {other}"),
    };
    app.insert_resource(railway).insert_resource(game::clock::Clock::default());
    app.insert_resource(game::saves::Saves::within(folder.join("saves")));
    if wanted.first().is_none_or(|play| play != "sound") {
        app.insert_resource(game::sound::Speakers::silent());
    }
    play(&mut app, folder, steps);
    app.run();
    match plays::checks::FAILURES.load(Ordering::Relaxed) {
        0 => ExitCode::SUCCESS,
        count => {
            eprintln!("{count} checks failed");
            ExitCode::FAILURE
        }
    }
}
