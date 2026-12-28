//! Everything that can be put in a train: locomotives and railcars by what drives them and wagons
//! by what they carry, then the classes of that kind, then the liveries of the chosen class.

use super::pictures::Pictures;
use super::theme::{MUTED, small_font};
use super::widgets::{
    Button, PICTURE_HEIGHT, ROW_HEIGHT, choice, column, draw_vehicle, note, row, siding_face, size_of, title, write,
};
use bevy_egui::egui::{Align2, Rect, Ui, vec2};
use sim::math::sum;
use sim::trains::{ALL_VEHICLES, Car, Vehicle, VehicleKind};
use std::collections::HashMap;

/// What locomotives and what wagons there are.
static FAMILIES: [(&str, &[(VehicleKind, &str)]); 2] = [
    (
        "Hnací vozy",
        &[
            (VehicleKind::Electric, "Elektrické"),
            (VehicleKind::Diesel, "Dieselové"),
            (VehicleKind::Railcar, "Motorové vozy"),
        ],
    ),
    ("Vagony", &[(VehicleKind::Passenger, "Osobní"), (VehicleKind::Freight, "Nákladní")]),
];

/// Pixels per metre of the pictures.
const SCALE: f32 = 6.0;
const NAME_HEIGHT: f32 = 20.0;
const MARGIN: f32 = 4.0;
const LEAST_WIDTH: f32 = 124.0;
const LIVERY_HEIGHT: f32 = PICTURE_HEIGHT * SCALE + 6.0 + NAME_HEIGHT + 2.0 * MARGIN;

/// Which page of the catalogue is open.
#[derive(Debug, Default)]
pub struct Catalogue {
    family: usize,
    /// The kind last looked at in each family, and the class last looked at of each kind.
    kinds: [usize; 2],
    classes: HashMap<VehicleKind, usize>,
    /// Wagons come with a load.
    is_loaded: bool,
}

impl Catalogue {
    /// Returns the vehicle that is clicked, or its whole unit.
    pub fn show(&mut self, ui: &mut Ui, pictures: &Pictures, title_width: f32) -> Option<Vec<Car>> {
        column(ui, 4.0, |ui| {
            row(ui, 1.0, ROW_HEIGHT, |ui| {
                title(ui, "Druh", title_width);
                ui.add_space(7.0);
                self.family =
                    choice(ui, "Family", &FAMILIES.map(|f| f.0), Some(self.family), &[]).unwrap_or(self.family);
                ui.add_space(15.0);
                let names: Vec<_> = FAMILIES[self.family].1.iter().map(|kind| kind.1).collect();
                let kind = &mut self.kinds[self.family];
                *kind = choice(ui, &format!("Kind{}_", self.family), &names, Some(*kind), &[]).unwrap_or(*kind);
                if FAMILIES[self.family].1[*kind].0 == VehicleKind::Freight {
                    ui.add_space(15.0);
                    let chosen = choice(ui, "Cargo", &["Prázdné", "Naložené"], Some(self.is_loaded.into()), &[]);
                    self.is_loaded = chosen.map_or(self.is_loaded, |i| i == 1);
                }
            });
            self.page(ui, pictures, title_width)
        })
    }

    /// The classes of a kind, and under them the liveries of the chosen one. All pages are equally
    /// high, so that the tray does not jump.
    fn page(&mut self, ui: &mut Ui, pictures: &Pictures, title_width: f32) -> Option<Vec<Car>> {
        let (kind, name) = FAMILIES[self.family].1[self.kinds[self.family]];
        let classes = classes_of(kind);
        if classes.is_empty() {
            row(ui, 0.0, ROW_HEIGHT + 4.0 + LIVERY_HEIGHT, |ui| {
                note(ui, &format!("{name} vozy v nabídce zatím nejsou."));
            });
            return None;
        }
        let chosen = self.classes.entry(kind).or_default();
        row(ui, 1.0, ROW_HEIGHT, |ui| {
            title(ui, "Model", title_width);
            ui.add_space(7.0);
            let names: Vec<_> = classes.iter().map(|class| class[0].class).collect();
            let tooltips: Vec<_> =
                classes.iter().map(|class| format!("{}\n{}", class[0].class, class[0].unit_specification())).collect();
            *chosen = choice(ui, "Model", &names, Some(*chosen), &tooltips).unwrap_or(*chosen);
        });
        row(ui, 1.0, LIVERY_HEIGHT, |ui| {
            title(ui, "Nátěr", title_width);
            ui.add_space(7.0);
            let car_of = if self.is_loaded { Car::loaded } else { Car::new };
            let units = classes[*chosen].iter().map(|vehicle| (vehicle, vehicle.unit().into_iter().map(car_of)));
            let clicked = units.filter_map(|(vehicle, unit)| {
                let unit: Vec<Car> = unit.collect();
                livery(ui, pictures, vehicle, &unit).then_some(unit)
            });
            clicked.last()
        })
    }
}

/// The vehicles of each class of a kind, in the order of the catalogue.
fn classes_of(kind: VehicleKind) -> Vec<Vec<Vehicle>> {
    let mut classes: Vec<Vec<Vehicle>> = Vec::new();
    for vehicle in ALL_VEHICLES.iter().copied().filter(|vehicle| vehicle.kind == kind) {
        match classes.iter_mut().find(|class| class[0].class == vehicle.class) {
            Some(class) => class.push(vehicle),
            None => classes.push(vec![vehicle]),
        }
    }
    classes
}

/// A vehicle, or a whole unit, with the name of its livery under it.
fn livery(ui: &mut Ui, pictures: &Pictures, vehicle: Vehicle, unit: &[Car]) -> bool {
    let length = sum(unit.iter().map(|car| car.vehicle.length)) * SCALE;
    let width = ((length + 8.0).max(LEAST_WIDTH) + 2.0 * MARGIN).round();
    let (_, rect) = ui.allocate_space(vec2(width, LIVERY_HEIGHT));
    let name = format!("Vehicle{}", vehicle.icon);
    let tooltip = format!("{}\n{}\nKlepnutím přidáš na konec vlaku", vehicle.name(), vehicle.unit_specification());
    let response = Button::new(&name, rect.size()).tooltip(&tooltip).show_at(ui, rect);

    let size = vec2(width - 2.0 * MARGIN, PICTURE_HEIGHT * SCALE + 6.0);
    let ground = Rect::from_min_size(rect.min + vec2(MARGIN, MARGIN), size);
    ui.painter().add(siding_face().shape(ground));
    let mut at = ground.min + vec2(((size.x - length) / 2.0).round(), 3.0);
    for car in unit {
        let size = size_of(car.vehicle, SCALE);
        draw_vehicle(ui, pictures, car, Rect::from_min_size(at, size));
        at.x += size.x;
    }
    let under = Rect::from_min_max(rect.left_bottom() - vec2(0.0, NAME_HEIGHT + 1.0), rect.max - vec2(0.0, 1.0));
    write(ui, under, Align2::CENTER_CENTER, vehicle.livery, small_font(), MUTED);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_found() {
        let kinds = FAMILIES.iter().flat_map(|family| family.1).map(|kind| kind.0);
        let found: usize = kinds.flat_map(classes_of).map(|class| class.len()).sum();
        assert_eq!(found, ALL_VEHICLES.len());
    }
}
