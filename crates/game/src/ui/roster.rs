//! Every vehicle on the map, listed by the trains they are in.

use super::info::{load_of, state_of};
use super::pictures::Pictures;
use super::theme::{INK, IVORY, bold_font, text_font};
use super::timetables::tell_delay;
use super::widgets::{
    Button, PICTURE_HEIGHT, Style, choice, column, cut_text, draw_vehicle, note, separator, siding_face, size_of, well,
    width_of, write,
};
use super::window::Window;
use crate::keys::{Action, Keys};
use crate::tools::{TrackMode, Wish};
use bevy_egui::egui::{Align2, Context, Rect, ScrollArea, Ui, vec2};
use sim::math::sum;
use sim::trains::{Car, Fleet, Train};

const PICTURE_SCALE: f32 = 3.2;
const LIST_WIDTH: f32 = 372.0;
const LIST_HEIGHT: f32 = 330.0;
const ROW: f32 = PICTURE_HEIGHT * PICTURE_SCALE + 8.0;

/// Which vehicles are listed.
type Filter = fn(&Train, &Car) -> bool;

const FILTERS: [(&str, Filter); 4] = [
    ("Vše", |_, _| true),
    ("Hnací vozy", |_, car| car.vehicle.is_powered()),
    ("Vagony", |_, car| !car.vehicle.is_powered()),
    ("Odstavené", |train, _| !train.is_powered()),
];

/// `marked` is the number of the selected vehicle. Returns whether the window is to be closed.
pub fn show_roster(
    ctx: &Context,
    pictures: &Pictures,
    fleet: &Fleet,
    keys: &Keys,
    marked: Option<i32>,
    filter: &mut usize,
    wishes: &mut Vec<Wish>,
) -> bool {
    let window = Window { name: "Roster", title: "Správce vozů", is_on_right: false };
    window.show(ctx, pictures, |ui| {
        let chosen = ui.horizontal(|ui| choice(ui, "Filter", &FILTERS.map(|f| f.0), Some(*filter), &[])).inner;
        *filter = chosen.unwrap_or(*filter);
        let mut trains: Vec<_> = fleet.trains().values().collect();
        trains.sort_by_key(|train| !train.is_powered());
        well(ui, |ui| {
            ui.set_min_size(vec2(LIST_WIDTH, LIST_HEIGHT));
            let area = ScrollArea::vertical().id_salt("Roster").auto_shrink(false);
            area.max_height(LIST_HEIGHT).max_width(LIST_WIDTH).show(ui, |ui| {
                let width = ui.available_width() - 6.0;
                ui.set_max_width(width);
                column(ui, 1.0, |ui| list(ui, pictures, fleet, keys, &trains, marked, FILTERS[*filter].1, wishes));
            });
        });
        let cars = || trains.iter().flat_map(|train| train.cars());
        let engines = cars().filter(|car| car.vehicle.is_powered()).count();
        let mass = sum(cars().map(Car::mass));
        let others = cars().count() - engines;
        note(ui, &format!("Na mapě: hnací vozy {engines}, vagony {others}, celkem {} t", mass.round()));
    })
}

fn list(
    ui: &mut Ui,
    pictures: &Pictures,
    fleet: &Fleet,
    keys: &Keys,
    trains: &[&Train],
    marked: Option<i32>,
    shows: Filter,
    wishes: &mut Vec<Wish>,
) {
    let mut is_empty = true;
    for train in trains {
        let cars: Vec<_> = train.cars().iter().filter(|car| shows(train, car)).collect();
        if cars.is_empty() {
            continue;
        }
        if !is_empty {
            separator(ui);
        }
        is_empty = false;
        head(ui, fleet, train, fleet.distance_left(train));
        for car in cars {
            if show_car(ui, pictures, car, marked == Some(car.id)) {
                wishes.push(Wish::ShowCar(train.id(), car.id));
            }
        }
    }
    if is_empty {
        let is_any = !trains.is_empty();
        let letter = keys.letter(Action::Tool(TrackMode::Train));
        let hint = format!("Na mapě zatím nic nestojí. Vlak postavíš nástrojem Nový vlak ({letter}).");
        note(ui, if is_any { "Takové vozy na mapě nejsou." } else { &hint });
    }
}

/// The name of a train and what it is doing.
fn head(ui: &mut Ui, fleet: &Fleet, train: &Train, left: f32) {
    const HEIGHT: f32 = 24.0;
    const GAP: f32 = 10.0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
    let name = ui.painter().layout_no_wrap(fleet.name_of(train), bold_font(), IVORY);
    let mut taken = name.size().x.ceil() + GAP;
    write(ui, rect, Align2::LEFT_CENTER, &fleet.name_of(train), bold_font(), IVORY);
    if let Some((delay, color)) = tell_delay(fleet, train) {
        let mut room = rect;
        room.min.x += taken;
        write(ui, room, Align2::LEFT_CENTER, &delay, text_font(), color);
        taken += width_of(ui, &delay).ceil() + GAP;
    }
    let (state, color) = state_of(fleet, train, left);
    let state = cut_text(ui, &state, text_font(), color, rect.width() - taken);
    let place = Align2::RIGHT_CENTER.align_size_within_rect(state.size(), rect).min.round();
    ui.painter().galley(place, state, color);
}

fn show_car(ui: &mut Ui, pictures: &Pictures, car: &Car, is_marked: bool) -> bool {
    const NUMBER: f32 = 24.0;
    const PICTURE: f32 = 92.0;
    const GAP: f32 = 8.0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW));
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let vehicle = car.vehicle;
    let load = load_of(car).map_or_else(String::new, |load| format!("\n{load}"));
    let about = vehicle.specification();
    let tooltip = format!("{}\n{about}{load}\nKlepnutím ho ukážeš na mapě", vehicle.name());
    let name = format!("Row{}", car.id);
    let button = Button::new(&name, rect.size()).style(Style::Row).pressed(is_marked).tooltip(&tooltip);
    let response = button.show_at(ui, rect);

    // The row turns light when it is marked.
    let ink = if is_marked || response.is_pointer_button_down_on() { INK } else { IVORY };
    let mut room = rect.shrink2(vec2(4.0, 0.0));
    let number = Rect::from_min_size(room.min, vec2(NUMBER, ROW));
    write(ui, number, Align2::RIGHT_CENTER, &car.id.to_string(), text_font(), ink);
    room.min.x += NUMBER + GAP;
    let ground = Rect::from_min_size(room.min, vec2(PICTURE.max(vehicle.length * PICTURE_SCALE + 8.0), ROW));
    ui.painter().add(siding_face().shape(ground));
    let picture = Rect::from_center_size(ground.center(), size_of(vehicle, PICTURE_SCALE));
    draw_vehicle(ui, pictures, car, picture);
    room.min.x = ground.max.x + GAP;
    let name = cut_text(ui, &vehicle.name(), text_font(), ink, room.width());
    let place = Align2::LEFT_CENTER.align_size_within_rect(name.size(), room).min.round();
    ui.painter().galley(place, name, ink);
    response.clicked()
}
