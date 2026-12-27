//! Games that come with this one, to be played as they are. The example `build_scenarios` makes them.

use crate::railway::Railway;
use sim::saves::SavedView;

/// A place that is ready to be played.
#[derive(Debug)]
pub struct Scenario {
    pub name: &'static str,
    /// What there is to be seen and done.
    pub about: &'static str,
    game: &'static str,
}

pub const SCENARIOS: [Scenario; 3] = [
    Scenario {
        name: "Jihlava",
        about: "Hlavní nádraží se skutečnými kolejemi, návěstidly a nástupišti. Čtrnáct souprav, rychlík právě vjíždí.",
        game: include_str!("../../../assets/scenarios/jihlava.json"),
    },
    Scenario {
        name: "Jihlava – obě nádraží",
        about: "Hlavní nádraží a Jihlava město s tratí mezi nimi. Vlaky přijíždějí tunely od Havlíčkova Brodu, Třebíče a Horní Cerekve a jezdí podle jízdního řádu.",
        game: include_str!("../../../assets/scenarios/jihlava_mesto.json"),
    },
    Scenario {
        name: "Brno",
        about: "Židenice, hlavní a dolní nádraží, Horní Heršpice a všechny spojky mezi nimi. Z osmi směrů přijíždějí tunely vlaky podle jízdního řádu. Mapa 6 × 6 km, 115 km kolejí.",
        game: include_str!("../../../assets/scenarios/brno.json"),
    },
];

/// Their track comes from there, whose licence asks for this.
pub const SOURCE: &str = "Koleje podle OpenStreetMap, © přispěvatelé OpenStreetMap, licence ODbL";

impl Scenario {
    pub fn begin(&self) -> (Railway, Option<SavedView>) {
        Railway::read(self.game).expect("it came with the game")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_can_be_played() {
        for scenario in &SCENARIOS {
            let (railway, _) = scenario.begin();
            assert!(!railway.fleet.trains().is_empty(), "{} has trains", scenario.name);
        }
    }
}
