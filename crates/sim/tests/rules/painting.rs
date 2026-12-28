//! Ground that the player paints.

use sim::map::Map;
use sim::math::vec2;
use sim::saves::{SaveError, SavedGame};
use sim::tile_grid::GroundType::{self, Dirt, Grass, Rock};
use sim::tracks::TrackNetwork;
use sim::trains::Fleet;

fn kinds(network: &TrackNetwork, tiles: &[i32]) -> Vec<GroundType> {
    tiles.iter().map(|tile| network.ground().get(tile).copied().unwrap_or_default()).collect()
}

#[test]
fn a_brush_covers_tiles() {
    let map = Map::of(1);
    assert_eq!(map.tiles_within(vec2(0.1, 0.1), 0.0), [512 * 1024 + 512], "the one it points at");
    let round = map.tiles_within(vec2(2.0, 2.0), 10.0);
    // Those whose middle is within 10 m.
    assert_eq!(round.len(), 21);
    assert!(round.is_sorted());
    let corner = map.tiles_within(vec2(-2048.0, -2048.0), 25.0);
    assert!(!corner.is_empty() && corner.iter().all(|tile| (0..1024 * 1024).contains(tile) && tile % 1024 < 10));
    assert_eq!(map.tiles_within(vec2(2048.0, 2048.0), 0.0), [1024 * 1024 - 1], "the edge belongs to the last one");
}

#[test]
fn a_stroke_is_undone_at_once() {
    let mut network = TrackNetwork::new();
    assert!(network.paint_ground(&[5, 6, 7], Rock, false));
    assert!(network.paint_ground(&[7, 8], Dirt, true));
    assert_eq!(kinds(&network, &[5, 6, 7, 8, 9]), [Rock, Rock, Dirt, Dirt, Grass]);
    assert!(!network.paint_ground(&[7, 8], Dirt, false), "nothing is new");
    assert!(network.paint_ground(&[5, 7], Grass, false));
    assert_eq!(network.ground().len(), 2, "grass is what is there without paint");
    assert!(network.undo());
    assert_eq!(kinds(&network, &[5, 6, 7, 8]), [Rock, Rock, Dirt, Dirt]);
    assert!(network.undo());
    assert!(network.ground().is_empty());
    assert!(!network.undo());
}

#[test]
fn painting_leaves_the_track_alone() {
    let mut network = TrackNetwork::new();
    let before = network.revision();
    network.paint_ground(&[1], Rock, false);
    assert_eq!(network.revision(), before, "trains and signals need not look at it again");
}

fn painted() -> Fleet {
    let mut fleet = Fleet::default();
    fleet.edit(|network| {
        network.paint_ground(&[0, 1, 2, 1023, 1024], Rock, false);
        network.paint_ground(&[3, 4, 1024 * 1024 - 1], Dirt, false)
    });
    fleet
}

#[test]
fn painted_ground_is_saved() {
    let fleet = painted();
    let text = SavedGame::of(None, &fleet).write();
    let mut other = Fleet::default();
    SavedGame::read(&text).expect("a good file is read").play(&mut other);
    assert_eq!(other.network().ground(), fleet.network().ground());
    assert_eq!(fleet.network().save().ground.len(), 4, "in runs");
    let plain = SavedGame::of(None, &Fleet::default()).write();
    assert!(!plain.contains("Ground"), "grass is left out");
    SavedGame::read(&plain).expect("older games have none").play(&mut other);
    assert!(other.network().ground().is_empty(), "nothing is left of the game before");
}

#[test]
fn broken_ground_is_refused() {
    let good = SavedGame::of(None, &painted());
    let refuses = |change: fn(&mut SavedGame)| {
        let mut game = good.clone();
        change(&mut game);
        assert_eq!(SavedGame::read(&game.write()).err(), Some(SaveError::Broken));
    };
    refuses(|game| game.network.ground[0].from = -1);
    refuses(|game| game.network.ground[0].count = 0);
    refuses(|game| game.network.ground[0].count = i32::MAX);
    refuses(|game| game.network.ground[3].count = 2);
    refuses(|game| game.network.ground[1].from = 2);
    refuses(|game| game.tiles = 512);
}
