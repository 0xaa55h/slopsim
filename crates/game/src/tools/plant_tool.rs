//! Plants and fells trees and bushes, one at a time or all within a circle. Dragging goes on with it.

use super::options::Options;
use super::scene::{Ghost, Preview, Scene};
use glam::Vec2;
use sim::map::{Plant, PlantKind, plan_many, plan_one};
use sim::tracks::TrackNetwork;
use sim::trains::Fleet;

/// Metres to drag from one single plant to the next.
const BETWEEN_TREES: f32 = 6.0;
const BETWEEN_BUSHES: f32 = 2.5;

/// Planting or felling that goes on for as long as the button is held.
#[derive(Clone, Copy, Debug)]
struct Stroke {
    is_felling: bool,
    last: Vec2,
}

#[derive(Debug, Default)]
pub struct PlantTool {
    variant: i32,
    stroke: Option<Stroke>,
}

impl PlantTool {
    pub fn is_working(&self) -> bool {
        self.stroke.is_some()
    }

    /// Takes another tree of the kind.
    pub fn vary(&mut self) {
        self.variant += 1;
    }

    /// Begins a stroke. False if there is nothing here to plant or to fell.
    pub fn begin(&mut self, is_felling: bool, fleet: &mut Fleet, scene: &Scene, options: &Options) -> bool {
        self.stroke = None;
        let has_changed = self.work(is_felling, false, fleet, scene, options);
        if has_changed {
            self.stroke = Some(Stroke { is_felling, last: scene.ground() });
        }
        has_changed
    }

    /// Whether anything was planted or felled.
    pub fn drag(&mut self, fleet: &mut Fleet, scene: &Scene, options: &Options) -> bool {
        let Some(Stroke { is_felling, last }) = self.stroke else { return false };
        let step = if options.plant_reach > 0.0 {
            options.plant_reach / 3.0
        } else if is_felling {
            0.0
        } else if options.plant == Some(PlantKind::Bush) {
            BETWEEN_BUSHES
        } else {
            BETWEEN_TREES
        };
        let ground = scene.ground();
        if ground == last || ground.distance(last) < step {
            return false;
        }
        self.stroke = Some(Stroke { is_felling, last: ground });
        self.work(is_felling, true, fleet, scene, options)
    }

    pub fn end(&mut self) {
        self.stroke = None;
    }

    /// All of a stroke is undone in one step.
    fn work(&mut self, is_felling: bool, continues: bool, fleet: &mut Fleet, scene: &Scene, options: &Options) -> bool {
        let plants = if is_felling { felling(scene, options) } else { self.planting(fleet.network(), scene, options) };
        if plants.is_empty() {
            return false;
        }
        let (planted, felled) = if is_felling { (&[][..], &plants[..]) } else { (&plants[..], &[][..]) };
        fleet.edit(|network| network.change_plants(planted, felled, continues));
        self.vary();
        true
    }

    fn planting(&self, network: &TrackNetwork, scene: &Scene, options: &Options) -> Vec<Plant> {
        let (ground, reach) = (scene.ground(), options.plant_reach);
        let standing = scene.plants.within(ground, reach.max(1.0) + BETWEEN_TREES);
        if reach > 0.0 {
            plan_many(network, &standing, options.plant, ground, reach)
        } else {
            plan_one(network, &standing, options.plant, ground, self.variant).into_iter().collect()
        }
    }

    pub fn preview_planting(
        &self,
        network: &TrackNetwork,
        scene: &Scene,
        options: &Options,
        preview: &mut Preview,
    ) -> String {
        let (ground, reach) = (scene.ground(), options.plant_reach);
        let plants = self.planting(network, scene, options);
        let count = plants.len();
        let radius = if reach > 0.0 { reach } else { plants.first().map_or(1.5, Plant::crown) };
        preview.circle(scene, ground, radius, count > 0);
        if count > 0 {
            preview.ghost = Some(Ghost::Plants(plants));
        }
        match (reach > 0.0, count) {
            (true, 0) => "Tady už není místo".into(),
            (false, 0) => "Překáží kolej, stavba nebo jiný strom".into(),
            (true, _) => format!("Klepnutím nebo tažením zasadíš: {count}"),
            (false, _) => "Klepnutím zasadíš, {R} vybere jiný".into(),
        }
    }
}

fn felling(scene: &Scene, options: &Options) -> Vec<Plant> {
    if options.plant_reach > 0.0 {
        scene.plants.within(scene.ground(), options.plant_reach)
    } else {
        scene.plants.find_under(&scene.sight, scene.mouse).into_iter().collect()
    }
}

/// None if there is nothing here to fell.
pub fn preview_felling(scene: &Scene, options: &Options, preview: &mut Preview) -> Option<String> {
    let plants = felling(scene, options);
    if options.plant_reach > 0.0 {
        preview.circle(scene, scene.ground(), options.plant_reach, false);
        return (!plants.is_empty()).then(|| format!("Klepnutím nebo tažením pokácíš: {}", plants.len()));
    }
    let plant = plants.first()?;
    preview.circle(scene, plant.place, plant.crown(), false);
    Some(format!("Klepnutím pokácíš: {}, {:.0} m", plant.kind.name().to_lowercase(), plant.size))
}
