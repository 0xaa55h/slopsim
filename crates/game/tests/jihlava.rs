//! Compares the station of Jihlava that is built from tests/data with the one that the C# game built.

#[path = "../examples/build_jihlava.rs"]
mod build_jihlava;

use serde_json::Value;
use sim::saves::SavedGame;

/// Metres and radians.
const NEAR: f64 = 0.001;

#[test]
fn the_same_station_is_built() {
    let railway = build_jihlava::build(include_str!("../../../tests/data/jihlava.json"));
    let mut built = SavedGame::of(railway.seed, None, &railway.fleet);
    let mut expected =
        SavedGame::read(include_str!("../../../tests/golden/jihlava_start.json")).expect("the saved game is whole");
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
            assert!(apart.is_some_and(|apart| apart < NEAR), "{place}: {built} instead of {expected}");
        }
        _ => assert_eq!(built, expected, "{place}"),
    }
}
