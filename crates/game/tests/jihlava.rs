//! Compares the station of Jihlava that is built from tests/data with the one that the C# game built. That one had no names,
//! trains stopped 5 m before main signals, and lights did not show 50, 70, 90 and 110 km/h.

#[path = "../examples/build_scenarios.rs"]
mod build_scenarios;

use serde_json::Value;
use sim::saves::SavedGame;
use sim::signals::SignalAspect;

/// Metres and radians.
const NEAR: f64 = 0.001;
/// Metres. Where a platform begins on a very gentle curve comes from angles at a centre that is up to hundreds of
/// kilometres away. The last digit of those is worth centimetres, and sines and arctangents differ there between systems.
const NEAR_ALONG: f64 = 0.03;

#[test]
fn the_same_station_is_built() {
    let railway = build_scenarios::jihlava(include_str!("../../../tests/data/jihlava.json"));
    let mut built = SavedGame::of(None, &railway.fleet);
    let mut expected =
        SavedGame::read(include_str!("../../../tests/golden/jihlava_start.json")).expect("the saved game is whole");
    let names = railway.fleet.control().names();
    let named = built.network.signal_names.iter().filter(|(id, name)| names.signal(*id) == Some(name)).count();
    assert_eq!((named, built.network.track_names.len()), (71, 29), "the real names");
    built.network.signal_names.clear();
    built.network.track_names.clear();
    let trips = expected.fleet.trains.iter_mut().filter_map(|train| train.trip.as_mut());
    trips.for_each(|trip| trip.stop -= 5.0);
    for (built, expected) in built.fleet.trains.iter_mut().zip(&expected.fleet.trains) {
        for (built, expected) in built.steps.iter_mut().zip(&expected.steps) {
            if SignalAspect::announced(built.limit) == expected.limit {
                built.limit = expected.limit;
            }
        }
    }

    // Sets come out in another order.
    for game in [&mut built, &mut expected] {
        game.control.occupied.sort();
        let felled = game.network.felled.as_mut().expect("it knows of felled trees");
        felled.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("they are numbers"));
        game.control.routes.iter_mut().for_each(|route| route.used.sort());
    }
    let values = [built, expected].map(|game| serde_json::to_value(game).expect("it can be written"));
    compare("", &values[0], &values[1]);
}

fn compare(place: &str, built: &Value, expected: &Value) {
    match (built, expected) {
        (Value::Object(built), Value::Object(expected)) => {
            assert!(built.keys().eq(expected.keys()), "{place}");
            built.iter().for_each(|(name, value)| compare(&format!("{place}/{name}"), value, &expected[name]));
        }
        (Value::Array(built), Value::Array(expected)) => {
            assert_eq!(built.len(), expected.len(), "{place}");
            for (i, (built, expected)) in built.iter().zip(expected).enumerate() {
                compare(&format!("{place}/{i}"), built, expected);
            }
        }
        (Value::Number(built), Value::Number(expected)) => {
            let apart = built.as_f64().zip(expected.as_f64()).map(|(a, b)| (a - b).abs());
            let near = if is_where_a_platform_runs(place) { NEAR_ALONG } else { NEAR };
            assert!(apart.is_some_and(|apart| apart < near), "{place}: {built} instead of {expected}");
        }
        _ => assert_eq!(built, expected, "{place}"),
    }
}

/// Whether it is the start or the length of a curve beside a platform, not its heading or curvature.
fn is_where_a_platform_runs(place: &str) -> bool {
    let parts: Vec<&str> = place.split('/').collect();
    matches!(parts[..], ["", "Network", "Platforms", _, "Path", _, "0" | "1" | "3"])
}
