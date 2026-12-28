//! What the chosen tool offers and how it is used, under the strip with the menus.

use super::consist::{Clicked, Consist};
use super::info::facts_of;
use super::offers::offers_of;
use super::pictures::Pictures;
use super::signal_settings::signal_settings;
use super::theme::{Face, IVORY, MUTED, PLATE, bold_font, small_font};
use super::widgets::{Button, ROW_HEIGHT, choice, choice_width, column, framed, label, note, row, title};
use super::window::{GAP, STRIP_HEIGHT, set_tray};
use super::{Catalogue, loading_caption};
use crate::keys::Keys;
use crate::tools::mode::{GROUPS, Tool, every_tool};
use crate::tools::{Options, Tools, TrackMode, Wish};
use bevy_egui::egui::{Area, Context, Id, Margin, Order, Ui, vec2};
use sim::trains::Car;

const SMALL_BUTTON: f32 = 26.0;
const TITLE_WIDTH: f32 = 62.0;
/// Between two columns of options.
const COLUMN_GAP: f32 = 22.0;
/// Pixels per metre of vehicles in the planner, and its width.
const PICTURE_SCALE: f32 = 4.0;
const PLANNER_WIDTH: f32 = 640.0;

/// Returns whether anything was chosen.
pub fn show_tray(
    ctx: &Context,
    pictures: &Pictures,
    keys: &Keys,
    tools: &mut Tools,
    catalogue: &mut Catalogue,
    wishes: &mut Vec<Wish>,
) -> bool {
    let mode = tools.mode();
    let (name, help) = match every_tool().find(|tool| tool.mode == mode) {
        Some(tool) => (tool.name, tool.help(keys)),
        None if tools.collects_calls_for().is_some() => {
            ("Stanice jízdního řádu", "Klepej na stanice za sebou. Pravým tlačítkem skončíš.".into())
        }
        None => {
            set_tray(ctx, None);
            return false;
        }
    };
    let options = &mut tools.options;
    let before = options.clone();
    let place = ctx.content_rect().left_top() + vec2(0.0, STRIP_HEIGHT);
    // Each tool has a tray of its own, as their sizes differ.
    let area = Area::new(Id::new(("Tray", mode as u8))).order(Order::Middle).fade_in(false);
    let shown = area.fixed_pos(place).show(ctx, |ui| {
        framed(ui, Face::raised(PLATE), Margin::same(6), |ui| {
            column(ui, GAP, |ui| {
                let group = GROUPS.iter().find(|group| group.tools.iter().any(|tool| tool.mode == mode));
                match group.filter(|group| group.tools.len() > 1) {
                    Some(group) => show_tabs(ui, pictures, keys, group.tools, mode, wishes),
                    None => drop(label(ui, name, bold_font(), IVORY)),
                }
                label(ui, &help, small_font(), MUTED);
                show_offers(ui, mode, options);
                match mode {
                    TrackMode::Signal => signal_settings(ui, pictures, "", 12, &mut options.signal),
                    TrackMode::Train => plan_train(ui, pictures, options, catalogue),
                    _ => {}
                }
            });
        });
    });
    set_tray(ctx, Some(shown.response.rect));
    *options != before
}

fn show_tabs(ui: &mut Ui, pictures: &Pictures, keys: &Keys, tools: &[Tool], mode: TrackMode, wishes: &mut Vec<Wish>) {
    row(ui, 1.0, SMALL_BUTTON, |ui| {
        for tool in tools {
            let (name, tooltip) = (format!("{:?}", tool.mode), tool.tooltip(keys));
            let tab = Button::icon(&name, pictures.icon(tool.icon), SMALL_BUTTON, &tooltip).beside(tool.name);
            if tab.pressed(tool.mode == mode).show(ui).clicked() {
                wishes.push(Wish::Toggle(tool.mode));
            }
        }
    });
}

/// In two columns.
fn show_offers(ui: &mut Ui, mode: TrackMode, options: &mut Options) {
    let offers: Vec<_> = offers_of(mode).iter().map(|offer| (offer, offer.captions())).collect();
    let first = offers.iter().step_by(2).map(|(_, captions)| choice_width(ui, captions)).fold(0.0, f32::max);
    column(ui, 4.0, |ui| {
        for pair in offers.chunks(2) {
            row(ui, 1.0, ROW_HEIGHT, |ui| {
                let start = ui.next_widget_position().x;
                for (i, (offer, captions)) in pair.iter().enumerate() {
                    if i == 1 {
                        let second = start + TITLE_WIDTH + 8.0 + first + COLUMN_GAP;
                        ui.add_space(second - ui.next_widget_position().x);
                    }
                    title(ui, offer.title(), TITLE_WIDTH);
                    ui.add_space(7.0);
                    if let Some(i) = choice(ui, &format!("{offer:?}"), captions, offer.chosen(options), &[]) {
                        offer.choose(options, i);
                    }
                }
            });
        }
    });
}

fn plan_train(ui: &mut Ui, pictures: &Pictures, options: &mut Options, catalogue: &mut Catalogue) {
    if let Some(cars) = catalogue.show(ui, pictures, TITLE_WIDTH) {
        options.cars.extend(cars);
    }
    let consist = Consist {
        name: "Planned",
        cars: &options.cars,
        scale: PICTURE_SCALE,
        width: ui.min_rect().width().max(PLANNER_WIDTH),
        help: "Klepnutím odebereš",
        marked: None,
        shows_marked: false,
        couplers: None,
    };
    if let Some(Clicked::Car(i)) = consist.show(ui, pictures) {
        take_out(&mut options.cars, i);
    }
    row(ui, 2.0, ROW_HEIGHT, |ui| {
        let right = ui.max_rect().min.x + ui.min_rect().width().max(PLANNER_WIDTH);
        note(ui, &facts_of(&options.cars));
        let clear = Button::text("ClearTrain", "Vyprázdnit");
        let (is_loading, caption) = loading_caption(&options.cars);
        let load = Button::text("LoadPlanned", caption).tooltip("Všechny vozy ve vlaku, které něco uvezou");
        let can_load = options.cars.iter().any(|car| car.vehicle.load.is_some());
        let width = clear.width(ui) + if can_load { load.width(ui) + 2.0 } else { 0.0 };
        ui.add_space(right - width - ui.next_widget_position().x);
        if can_load && load.show(ui).clicked() {
            for car in options.cars.iter_mut().filter(|car| car.vehicle.load.is_some()) {
                car.is_loaded = is_loading;
            }
        }
        if clear.show(ui).clicked() {
            options.cars.clear();
        }
    });
}

/// Removes a vehicle from the plan. A unit goes as a whole.
fn take_out(cars: &mut Vec<Car>, i: usize) {
    let (mut first, mut last) = (i, i);
    while first > 0 && cars[first - 1].is_joined_to(&cars[first]) {
        first -= 1;
    }
    while last + 1 < cars.len() && cars[last].is_joined_to(&cars[last + 1]) {
        last += 1;
    }
    cars.drain(first..=last);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::trains::ALL_VEHICLES;

    #[test]
    fn a_unit_is_taken_out_as_a_whole() {
        let unit = ALL_VEHICLES.iter().find(|vehicle| vehicle.unit().len() == 2).expect("there are units");
        let unit: Vec<Car> = unit.unit().into_iter().map(Car::new).collect();
        let mut cars = [&[Car::new(ALL_VEHICLES[0])], &unit[..], &unit].concat();
        take_out(&mut cars, 2);
        assert_eq!(cars.len(), 3);
        assert_eq!(cars[1..], unit);
        take_out(&mut cars, 0);
        assert_eq!(cars, unit);
    }
}
