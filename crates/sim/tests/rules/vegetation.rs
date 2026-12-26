//! Where plants grow and where they do not.

use sim::map::{
    Clearing, GRASS_SQUARE, Map, Plant, PlantKind, Vegetation, WOOD_SQUARE, cell_of, plan_many, plan_one, square_at,
    square_of,
};
use sim::math::{Rect, Vec2, vec2};
use sim::stations::{BuildingKind, PlatformWish, StationStyle, plan_building, plan_platform};
use sim::tracks::{TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork};
use std::collections::BTreeSet;

fn straight(from: Vec2, to: Vec2) -> (TrackNetwork, TrackCurve) {
    let mut network = TrackNetwork::new();
    let line = TrackCurve::straight(from, to);
    network.build(TrackAnchor::free(from), TrackAnchor::free(to), vec![line], TrackEquipment::default());
    (network, line)
}

#[test]
fn woods() {
    let plants = Vegetation { map: Map::of(1) };
    let squares: Vec<_> = (-8..8).flat_map(|y| (-8..8).map(move |x| (x, y))).collect();
    let counts: Vec<usize> = squares
        .iter()
        .map(|square| {
            let trees = plants.trees_in(*square);
            assert!(trees.iter().all(|p| square_at(p.place, WOOD_SQUARE) == *square), "every plant is in its square");
            trees.len()
        })
        .collect();
    let trees: usize = counts.iter().sum();
    assert!(trees > 15000 && trees < 90000, "the map has woods ({trees} plants)");
    assert!(counts.iter().max() > counts.iter().min().map(|least| 4 * least + 50).as_ref(), "and open country");
    assert_eq!(plants.trees_in((2, 3)), Vegetation { map: Map::of(1) }.trees_in((2, 3)), "same seed, same plants");
    assert_ne!(plants.trees_in((2, 3)), Vegetation { map: Map::of(2) }.trees_in((2, 3)), "another seed, others");
    assert!(plants.grass_in((3, -4)).iter().all(|p| square_at(p.place, GRASS_SQUARE) == (3, -4)), "so is all grass");
}

#[test]
fn clearings() {
    let (mut network, line) = straight(vec2(10.0, 100.0), vec2(250.0, 130.0));
    let wish = PlatformWish { style: StationStyle::Modern, has_roof: false, width: None };
    let platform = plan_platform(&network, line.point_at(50.0), vec2(0.0, 1.0), line.point_at(150.0), wish).platform;
    network.add_platform(platform.expect("there is room for it"));
    network.add_building(
        plan_building(&network, line.point_at(100.0) + vec2(-2.0, 14.0), BuildingKind::Country, 0).building,
    );
    network.add_obstacle(Rect::new(100.0, 200.0, 40.0, 40.0));
    let clearing = Clearing::in_square(&network, (0, 0), WOOD_SQUARE);
    // Everywhere, not only where something happens to grow.
    let kept = |kind, size| -> Vec<Vec2> {
        let places = (0..128).flat_map(|y| (0..128).map(move |x| vec2(x as f32, y as f32) * 2.0));
        places.filter(|place| clearing.is_free(&Plant { kind, place: *place, size, turn: 0.0, tone: 0.0 })).collect()
    };

    let tall = kept(PlantKind::Spruce, 12.0);
    assert!(
        tall.len() > 9000 && tall.iter().all(|p| line.distance_to(*p) > 20.0),
        "tall trees keep well away from track"
    );
    for place in &tall {
        assert!(network.buildings().values().all(|b| !b.contains(*place, 4.0)), "and from buildings");
        assert!(!network.obstacles()[0].grow(3.0).contains(*place), "and tunnels");
    }
    let low = kept(PlantKind::Bush, 1.5);
    assert!(low.len() > tall.len() && low.iter().all(|p| line.distance_to(*p) >= 6.5), "bushes come nearer");
    let grass = kept(PlantKind::Grass, 0.5);
    assert!(grass.len() > low.len(), "grass nearer still");
    assert!(grass.iter().all(|p| network.platforms().values().all(|o| !o.has(*p))), "but not onto platforms");
}

#[test]
fn planting() {
    let (network, _) = straight(vec2(0.0, 0.0), vec2(200.0, 0.0));
    let middle = vec2(100.0, 0.0);
    let kinds = [PlantKind::Spruce, PlantKind::Oak, PlantKind::Birch, PlantKind::Bush];
    for kind in [None].into_iter().chain(kinds.map(Some)) {
        let plants = plan_many(&network, &[], kind, middle, 25.0);
        assert!(plants.len() > 15, "a circle gets {} of {kind:?}", plants.len());
        assert!(
            plants.iter().all(|p| p.place.distance(middle) <= 25.0 && kind.is_none_or(|k| p.kind == k)),
            "{kind:?}"
        );
        assert!(plants.iter().all(|p| p.place.y.abs() - p.crown() > 2.5), "none of which reaches into the track");
        assert!(plan_many(&network, &plants, kind, middle, 25.0).is_empty(), "then it is full");
    }
    let mixture: BTreeSet<PlantKind> = plan_many(&network, &[], None, middle, 25.0).iter().map(|p| p.kind).collect();
    assert_eq!(mixture.len(), 3, "a mixture has every kind of tree");
    let oak = |standing: &[Plant], x: f32, z: f32, variant| {
        plan_one(&network, standing, Some(PlantKind::Oak), vec2(x, z), variant)
    };
    assert_eq!(oak(&[], 50.0, 3.0, 0), None, "a single one does not go onto track either");
    let one = oak(&[], 50.0, 9.0, 0).expect("but beside it");
    assert_eq!((one.kind, one.place), (PlantKind::Oak, vec2(50.0, 9.0)));
    assert_ne!(oak(&[], 50.0, 9.0, 1), Some(one), "and there are different ones");
    assert_eq!(oak(&[one], 50.5, 9.0, 0), None, "and not into another");
}

#[test]
fn felling() {
    let mut network = TrackNetwork::new();
    let one = plan_one(&network, &[], Some(PlantKind::Oak), vec2(50.0, 9.0), 0).expect("there is room");
    let wild = Vegetation { map: Map::of(1) }.trees_in((1, 1));
    network.change_plants(&[one], &[], false);
    network.change_plants(&[], &[one, wild[0], wild[1]], false);
    assert!(network.planted().is_empty(), "planted ones are gone when felled");
    assert!(network.felled().len() == 2 && network.felled().contains(&cell_of(wild[0].place)), "others are remembered");
    assert!(network.undo() && network.planted().len() == 1 && network.felled().is_empty(), "which undoes");
    network.change_plants(&[], &[wild[0]], false);
    network.change_plants(&[], &[wild[1]], true);
    assert!(
        network.felled().len() == 2 && network.undo() && network.felled().is_empty(),
        "and a stroke does in one step"
    );
    let cells: BTreeSet<_> = wild.iter().map(|p| cell_of(p.place)).collect();
    assert_eq!(cells.len(), wild.len(), "each wild one has a cell of its own");
    assert!(cells.iter().all(|cell| square_of(*cell) == (1, 1)));
}
