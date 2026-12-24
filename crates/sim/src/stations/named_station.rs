use super::Platform;
use crate::math::{Vec2, ceil_to_int, least};
use crate::tracks::TrackNetwork;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// What platforms and buildings near each other belong to. It is there as long as any of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NamedStation {
    pub id: i32,
    pub name: String,
}

impl NamedStation {
    pub const LONGEST_NAME: usize = 24;
}

// Metres from what the station has already to what still belongs to it.
const REACH: f32 = 250.0;
const SAMPLE_STEP: f32 = 25.0;

const NAMES: [&str; 32] = [
    "Lipová",
    "Březinka",
    "Nové Dvory",
    "Kamenice",
    "Podlesí",
    "Bystřice",
    "Vrbová",
    "Horní Lhota",
    "Javorník",
    "Doubrava",
    "Zámostí",
    "Olšany",
    "Skalka",
    "Dolní Ves",
    "Hradiště",
    "Rybníček",
    "Borová",
    "Lhotka",
    "Studenec",
    "Mlýnice",
    "Kopaniny",
    "Habrová",
    "Střítež",
    "Zálesí",
    "Újezd",
    "Hluboká",
    "Slatina",
    "Jasenná",
    "Polanka",
    "Hájek",
    "Červený Dvůr",
    "Stará Voda",
];

/// The first name that is still free.
pub fn next_station_name<'a>(stations: impl IntoIterator<Item = &'a NamedStation>) -> String {
    let taken: HashSet<&str> = stations.into_iter().map(|s| s.name.as_str()).collect();
    (1..)
        .flat_map(|round| NAMES.map(|name| if round == 1 { name.to_owned() } else { format!("{name} {round}") }))
        .find(|name| !taken.contains(name.as_str()))
        .expect("there is always another round")
}

/// The station that something built at these points belongs to, or none if it begins a new one.
pub fn station_near<'a>(network: &'a TrackNetwork, points: &[Vec2]) -> Option<&'a NamedStation> {
    let platforms =
        network.platforms().values().flat_map(|p| points_of(p).into_iter().map(|place| (p.station_id, place)));
    let buildings = network.buildings().values().map(|b| (b.station_id, b.place));
    let (mut nearest, mut reach) = (None, REACH);
    for (station, place) in platforms.chain(buildings) {
        let distance = least(points.iter().map(|p| p.distance(place)));
        if distance < reach {
            (nearest, reach) = (Some(station), distance);
        }
    }
    network.stations().get(&nearest?)
}

pub(super) fn points_of(platform: &Platform) -> Vec<Vec2> {
    let steps = ceil_to_int(platform.length() / SAMPLE_STEP).max(1);
    (0..=steps).map(|i| platform.point_at(platform.length() * i as f32 / steps as f32, 0.0)).collect()
}
