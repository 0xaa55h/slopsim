//! What tools let the player choose for the next thing they build.

use crate::tools::{Options, TrackMode};
use sim::map::PlantKind;
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tile_grid::GroundType;
use sim::tracks::{Catenary, Sleepers, TrackBed, crossover};

const TRACK_COUNTS: [i32; 6] = [1, 2, 3, 4, 5, 6];
/// 4 m on open line, 4.75 and 5 m in stations, the rest leaves room for platforms.
const SPACINGS: [f32; 6] = [4.0, 4.75, 5.0, 6.0, 10.0, 12.0];
const CATENARIES: [(Catenary, &str); 4] = [
    (Catenary::None, "Žádná"),
    (Catenary::Dc3kV, "3 kV"),
    (Catenary::Ac25kV, "25 kV"),
    (Catenary::Neutral, "Neutrální"),
];
/// None is up to the next track.
const PLATFORM_WIDTHS: [Option<f32>; 5] = [None, Some(3.0), Some(4.5), Some(6.0), Some(8.0)];
const PLATFORM_STYLES: [(StationStyle, bool, &str); 3] = [
    (StationStyle::Modern, false, "Moderní"),
    (StationStyle::Modern, true, "Moderní se střechou"),
    (StationStyle::Old, false, "Staré sypané"),
];
const BUILDINGS: [BuildingKind; 4] =
    [BuildingKind::Country, BuildingKind::Town, BuildingKind::Modern, BuildingKind::SignalBox];
/// None is a mixture of trees.
const PLANTS: [Option<PlantKind>; 5] =
    [None, Some(PlantKind::Spruce), Some(PlantKind::Oak), Some(PlantKind::Birch), Some(PlantKind::Bush)];
const PLANT_REACHES: [f32; 4] = [0.0, 10.0, 25.0, 50.0];
const GROUNDS: [GroundType; 3] = [GroundType::Grass, GroundType::Dirt, GroundType::Rock];
const GROUND_REACHES: [f32; 4] = PLANT_REACHES;

/// A row of buttons of which one is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Count,
    Spacing,
    Catenary,
    Etcs,
    Sleepers,
    Bed,
    CrossoverSpeed,
    PlatformStyle,
    PlatformWidth,
    CrosswalkStyle,
    BuildingKind,
    PlantKind,
    PlantReach,
    GroundKind,
    GroundReach,
}

/// Those of a tool, in the order in which they are shown.
pub fn offers_of(mode: TrackMode) -> &'static [Offer] {
    use Offer::*;
    match mode {
        TrackMode::Lay => &[Count, Spacing, Catenary, Etcs, Sleepers, Bed],
        TrackMode::Paint => &[Catenary, Etcs, Sleepers, Bed],
        TrackMode::Crossover => &[CrossoverSpeed],
        TrackMode::Platform => &[PlatformStyle, PlatformWidth],
        TrackMode::Crosswalk => &[CrosswalkStyle],
        TrackMode::Building => &[BuildingKind],
        TrackMode::Plant => &[PlantKind, PlantReach],
        TrackMode::Remove => &[PlantReach],
        TrackMode::Ground => &[GroundKind, GroundReach],
        _ => &[],
    }
}

fn number(metres: f32) -> String {
    metres.to_string().replace('.', ",")
}

fn place_of<T: PartialEq>(choices: impl IntoIterator<Item = T>, chosen: T) -> Option<usize> {
    choices.into_iter().position(|choice| choice == chosen)
}

impl Offer {
    pub fn title(self) -> &'static str {
        match self {
            Self::Count => "Počet kolejí",
            Self::Spacing => "Rozteč (m)",
            Self::Catenary => "Trolej",
            Self::Etcs => "ETCS",
            Self::Sleepers => "Pražce",
            Self::Bed => "Lože",
            Self::CrossoverSpeed => "Odbočkou",
            Self::PlatformStyle | Self::BuildingKind | Self::PlantKind => "Druh",
            Self::PlatformWidth => "Šířka (m)",
            Self::CrosswalkStyle => "Povrch",
            Self::PlantReach => "Stromy",
            Self::GroundKind => "Povrch",
            Self::GroundReach => "Štětec",
        }
    }

    pub fn captions(self) -> Vec<String> {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        match self {
            Self::Count => TRACK_COUNTS.map(|count| count.to_string()).into(),
            Self::Spacing => SPACINGS.map(number).into(),
            Self::Catenary => names(&CATENARIES.map(|(_, name)| name)),
            Self::Etcs => names(&["Ne", "Balízy"]),
            Self::Sleepers => names(&["Beton", "Dřevo"]),
            Self::Bed => names(&["Štěrk", "Pevné"]),
            Self::CrossoverSpeed => crossover::CHOICES.map(|(speed, _)| format!("{speed} km/h")).into(),
            Self::PlatformStyle => names(&PLATFORM_STYLES.map(|(.., name)| name)),
            Self::PlatformWidth => PLATFORM_WIDTHS.map(|width| width.map_or("Podle místa".into(), number)).into(),
            Self::CrosswalkStyle => names(&["Moderní", "Staré panely"]),
            Self::BuildingKind => names(&BUILDINGS.map(BuildingKind::name)),
            Self::PlantKind => names(&PLANTS.map(|kind| kind.map_or("Směs", PlantKind::name))),
            Self::PlantReach => {
                let name = |reach| if reach == 0.0 { "Po jednom".into() } else { format!("Okruh {reach:.0} m") };
                PLANT_REACHES.map(name).into()
            }
            Self::GroundKind => names(&GROUNDS.map(GroundType::name)),
            Self::GroundReach => {
                let name = |reach| if reach == 0.0 { "4 × 4 m".into() } else { format!("Okruh {reach:.0} m") };
                GROUND_REACHES.map(name).into()
            }
        }
    }

    pub fn chosen(self, options: &Options) -> Option<usize> {
        let equipment = options.equipment;
        match self {
            Self::Count => place_of(TRACK_COUNTS, options.track_count),
            Self::Spacing => place_of(SPACINGS, options.track_spacing),
            Self::Catenary => place_of(CATENARIES.map(|(wire, _)| wire), equipment.catenary),
            Self::Etcs => Some(usize::from(equipment.etcs)),
            Self::Sleepers => place_of([Sleepers::Concrete, Sleepers::Wood], equipment.sleepers),
            Self::Bed => place_of([TrackBed::Ballast, TrackBed::Slab], equipment.bed),
            Self::CrossoverSpeed => place_of(crossover::CHOICES.map(|(_, radius)| radius), options.crossover_radius),
            Self::PlatformStyle => place_of(
                PLATFORM_STYLES.map(|(style, has_roof, _)| (style, has_roof)),
                (options.platform.style, options.platform.has_roof),
            ),
            Self::PlatformWidth => place_of(PLATFORM_WIDTHS, options.platform.width),
            Self::CrosswalkStyle => place_of([StationStyle::Modern, StationStyle::Old], options.crosswalk),
            Self::BuildingKind => place_of(BUILDINGS, options.building),
            Self::PlantKind => place_of(PLANTS, options.plant),
            Self::PlantReach => place_of(PLANT_REACHES, options.plant_reach),
            Self::GroundKind => place_of(GROUNDS, options.ground),
            Self::GroundReach => place_of(GROUND_REACHES, options.ground_reach),
        }
    }

    pub fn choose(self, options: &mut Options, i: usize) {
        match self {
            Self::Count => options.track_count = TRACK_COUNTS[i],
            Self::Spacing => options.track_spacing = SPACINGS[i],
            Self::Catenary => options.equipment.catenary = CATENARIES[i].0,
            Self::Etcs => options.equipment.etcs = i == 1,
            Self::Sleepers => options.equipment.sleepers = [Sleepers::Concrete, Sleepers::Wood][i],
            Self::Bed => options.equipment.bed = [TrackBed::Ballast, TrackBed::Slab][i],
            Self::CrossoverSpeed => options.crossover_radius = crossover::CHOICES[i].1,
            Self::PlatformStyle => {
                let (style, has_roof, _) = PLATFORM_STYLES[i];
                options.platform = PlatformWish { style, has_roof, ..options.platform };
            }
            Self::PlatformWidth => options.platform.width = PLATFORM_WIDTHS[i],
            Self::CrosswalkStyle => options.crosswalk = [StationStyle::Modern, StationStyle::Old][i],
            Self::BuildingKind => options.building = BUILDINGS[i],
            Self::PlantKind => options.plant = PLANTS[i],
            Self::PlantReach => options.plant_reach = PLANT_REACHES[i],
            Self::GroundKind => options.ground = GROUNDS[i],
            Self::GroundReach => options.ground_reach = GROUND_REACHES[i],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::mode::every_tool;

    #[test]
    fn whatever_is_chosen_is_shown_as_chosen() {
        let mut options = Options::default();
        for offer in every_tool().flat_map(|tool| offers_of(tool.mode)) {
            assert!(offer.chosen(&options).is_some(), "{offer:?}");
            for i in 0..offer.captions().len() {
                offer.choose(&mut options, i);
                assert_eq!(offer.chosen(&options), Some(i), "{offer:?}");
            }
        }
    }
}
