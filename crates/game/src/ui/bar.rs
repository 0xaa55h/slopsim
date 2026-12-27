//! The bar along the bottom of the screen with the tools and a line that says what goes on, and a
//! tray above it with what the chosen tool offers.

use super::Interface;
use super::consist::{Clicked, Consist};
use super::info::facts_of;
use super::offers::offers_of;
use super::pictures::Pictures;
use super::signal_settings::signal_settings;
use super::theme::{Face, IVORY, PLATE, SUNKEN, bold_font, text_font};
use super::widgets::{
    Button, ROW_HEIGHT, choice, choice_width, column, cut_text, explain, framed, note, row, title, write,
};
use super::window::{BAR_HEIGHT, GAP};
use crate::clock::{Clock, TIME_SPEEDS};
use crate::keys::{Action, Keys};
use crate::saves::FileWish;
use crate::tools::mode::{GROUPS, Tool, every_tool};
use crate::tools::{Options, Tools, TrackMode, Wish};
use crate::ui::MenuWish;
use bevy_egui::egui::{Align2, Area, Context, Id, Margin, Order, Rect, Sense, Ui, pos2, vec2};
use sim::trains::{Car, Fleet, Vehicle};
use std::time::Duration;

const BUTTON: f32 = 38.0;
const SMALL_BUTTON: f32 = 28.0;
const TITLE_WIDTH: f32 = 62.0;
const TIME_WIDTH: f32 = 54.0;
/// Between two columns of options.
const COLUMN_GAP: f32 = 22.0;
/// Pixels per metre of vehicles in the planner, and its width.
const PICTURE_SCALE: f32 = 4.0;
const PLANNER_WIDTH: f32 = 640.0;

pub struct Bar<'a> {
    pub pictures: &'a Pictures,
    pub tools: &'a Tools,
    pub fleet: &'a Fleet,
    pub clock: &'a Clock,
    pub keys: &'a Keys,
    pub wishes: &'a mut Vec<Wish>,
}

impl Bar<'_> {
    pub fn show(mut self, ctx: &Context, interface: &mut Interface) {
        let screen = ctx.content_rect();
        let place = screen.left_bottom() - vec2(0.0, BAR_HEIGHT);
        let area = Area::new(Id::new("Bar")).order(Order::Middle).fade_in(false).fixed_pos(place);
        area.show(ctx, |ui| {
            let (_, rect) = ui.allocate_space(vec2(screen.width(), BAR_HEIGHT));
            ui.painter().add(Face::raised(PLATE).shape(rect));
            self.fill(ui, rect.shrink(4.0), interface);
        });
    }

    fn fill(&mut self, ui: &mut Ui, rect: Rect, interface: &mut Interface) {
        const GAP: f32 = 1.0;
        let mode = self.tools.mode();
        let full = vec2(BUTTON + 8.0, rect.height());
        let mut left = rect.min;
        for (i, group) in GROUPS.iter().enumerate() {
            let is_open = group.tools.iter().any(|tool| tool.mode == mode);
            if is_open {
                interface.last_used[i] = Some(mode);
            }
            let (name, tooltip) = match group.tools {
                // A group of one is that tool.
                [tool] => (format!("{:?}", tool.mode), tool.tooltip(self.keys)),
                tools => {
                    let keys: Vec<_> = tools.iter().map(|tool| tool.letter(self.keys).to_string()).collect();
                    (format!("Open{:?}", tools[0].mode), format!("{} ({})", group.caption, keys.join(", ")))
                }
            };
            let button = Button::icon(&name, self.pictures.icon(group.icon), BUTTON, &tooltip).pressed(is_open);
            if button.show_at(ui, Rect::from_min_size(left, full)).clicked() {
                self.wishes.push(Wish::Toggle(interface.last_used[i].unwrap_or(group.tools[0].mode)));
            }
            left.x += full.x + GAP;
        }

        let mut right = rect.max.x;
        let is_saving = interface.is_saving();
        let letter = |action| self.keys.letter(action);
        let tunnel = format!("Další tunel ({})\nUkáže další tunel na okraji mapy", letter(Action::ShowNextTunnel));
        let roster = format!("Správce vozů ({})\nVšechny hnací vozy a vagony na mapě", letter(Action::ShowRoster));
        let stations = format!("Správce stanic ({})\nVšechny stanice a zastávky na mapě", letter(Action::ShowStations));
        let timetables = "Jízdní řády\nKdy a kam vlaky samy jezdí, a kdo má přednost";
        for (name, icon, tooltip, is_pressed, wish) in [
            ("ShowMenu", "menu", "Hlavní menu (Esc)", false, Wish::Menu(MenuWish::Open)),
            ("ShowSaves", "save", "Uložit a načíst hru (Ctrl+S)", is_saving, Wish::File(FileWish::ToggleWindow)),
            ("Undo", "undo", "Zpět (Ctrl+Z)", false, Wish::Undo),
            ("Tunnel", "tunnel", &tunnel, false, Wish::ShowNextTunnel),
            ("ShowRoster", "fleet", &roster, interface.is_roster_open, Wish::ToggleRoster),
            ("OpenTimetables", "timetables", timetables, interface.timetables.is_open, Wish::ToggleTimetables),
            ("ShowStations", "stations", &stations, interface.is_list_of_stations_open, Wish::ToggleStations),
        ] {
            let button = Button::icon(name, self.pictures.icon(icon), BUTTON, tooltip).pressed(is_pressed);
            let place = Rect::from_min_size(pos2(right - full.x, rect.min.y), full);
            if button.show_at(ui, place).clicked() {
                self.wishes.push(wish);
            }
            right -= full.x + GAP;
        }
        right -= 4.0 + GAP;
        let small = vec2(SMALL_BUTTON + 8.0, SMALL_BUTTON);
        for i in (0..TIME_SPEEDS.len()).rev() {
            let corner = pos2(right - small.x, rect.center().y - small.y / 2.0);
            let place = Rect::from_min_size(corner, small);
            time_button(ui, self.pictures, self.clock, i, "", place, self.wishes);
            right -= small.x + GAP;
        }
        right -= 4.0;
        let time = self.fleet.time();
        let place = Rect::from_min_max(pos2(right - TIME_WIDTH, rect.min.y), pos2(right, rect.max.y));
        ui.painter().add(Face::sunken(SUNKEN).shape(place));
        write(ui, place, Align2::CENTER_CENTER, &time.to_string(), bold_font(), IVORY);
        let over = ui.interact(place, Id::new("TimeOfDay"), Sense::HOVER);
        explain(&over, &format!("Čas ve hře, {}. den", time.day()));
        right -= TIME_WIDTH + 4.0 + GAP;
        left.x += 4.0 + GAP;
        self.tell(ui, Rect::from_min_max(left, pos2(right, rect.max.y)), interface);
    }

    /// Says what the tool does, what is new, or what the trains are doing.
    fn tell(&self, ui: &Ui, rect: Rect, interface: &mut Interface) {
        ui.painter().add(Face::sunken(SUNKEN).shape(rect));
        let mut room = rect.shrink2(vec2(8.0, 2.0));
        let tool = tool_of(self.tools.mode());
        if let Some(tool) = tool {
            let name = ui.painter().layout_no_wrap(tool.name.into(), bold_font(), IVORY);
            write(ui, room, Align2::LEFT_CENTER, tool.name, bold_font(), IVORY);
            room.min.x += name.size().x.ceil() + 10.0;
        }
        let text = match (interface.news(self.tools.mode()), tool) {
            (Some((news, left)), _) => {
                ui.ctx().request_repaint_after(left);
                news.to_owned()
            }
            (None, Some(tool)) => tool.help(self.keys),
            (None, None) if self.tools.collects_calls_for().is_some() => {
                "Klepej na stanice za sebou. Pravým tlačítkem skončíš.".into()
            }
            (None, None) => sum_up(self.fleet),
        };
        let galley = cut_text(ui, &text, text_font(), IVORY, room.width());
        let place = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), room).min.round();
        ui.painter().galley(place, galley, IVORY);
    }
}

/// Chooses one of the speeds of time. `with` is what has to be held for its key to work, such as "Shift+".
pub fn time_button(
    ui: &mut Ui,
    pictures: &Pictures,
    clock: &Clock,
    i: usize,
    with: &str,
    place: Rect,
    wishes: &mut Vec<Wish>,
) {
    let (icon, tooltip) = match i {
        0 => ("pause", "Pauza (mezerník)".to_string()),
        1 => ("play", format!("Normální rychlost ({with}1)")),
        2 => ("fast", format!("3× rychleji ({with}2)")),
        _ => ("fastest", format!("10× rychleji ({with}3)")),
    };
    let name = format!("Time{i}");
    let button = Button::icon(&name, pictures.icon(icon), place.height(), &tooltip);
    if button.pressed(clock.speed() == TIME_SPEEDS[i]).show_at(ui, place).clicked() {
        wishes.push(Wish::SetTime(TIME_SPEEDS[i]));
    }
}

fn tool_of(mode: TrackMode) -> Option<&'static Tool> {
    every_tool().find(|tool| tool.mode == mode)
}

/// How many trains there are and what they do.
fn sum_up(fleet: &Fleet) -> String {
    if fleet.trains().is_empty() {
        return "Vyber nástroj, nebo klepni na návěstidlo.".into();
    }
    let trains = fleet.trains().values();
    let count = |counts: fn(&sim::trains::Train) -> bool| trains.clone().filter(|train| counts(train)).count();
    let going = count(|train| train.speed() > 0.0);
    let waiting = count(|train| train.speed() <= 0.0 && train.trip().is_some());
    let powered = count(sim::trains::Train::is_powered);
    let parked: usize = trains.filter(|train| !train.is_powered()).map(|train| train.cars().len()).sum();
    format!("Vlaky: {powered}, jede {going}, čeká {waiting}. Odstavené vozy: {parked}.")
}

/// What the chosen tool offers. Returns whether anything was chosen.
pub fn show_tray(
    ctx: &Context,
    pictures: &Pictures,
    keys: &Keys,
    mode: TrackMode,
    options: &mut Options,
    interface: &mut Interface,
    wishes: &mut Vec<Wish>,
) -> bool {
    let group = GROUPS.iter().find(|group| group.tools.iter().any(|tool| tool.mode == mode));
    let Some(group) = group else { return false };
    let before = options.clone();
    let place = ctx.content_rect().left_bottom() - vec2(0.0, BAR_HEIGHT);
    // Each tool has a tray of its own, as their sizes differ.
    let area = Area::new(Id::new(("Tray", mode as u8))).order(Order::Middle).fade_in(false);
    area.pivot(Align2::LEFT_BOTTOM).fixed_pos(place).show(ctx, |ui| {
        framed(ui, Face::raised(PLATE), Margin::same(6), |ui| {
            column(ui, GAP, |ui| {
                if group.tools.len() > 1 {
                    show_tabs(ui, pictures, keys, group.tools, mode, wishes);
                }
                show_offers(ui, mode, options);
                match mode {
                    TrackMode::Signal => signal_settings(ui, pictures, "", 12, &mut options.signal),
                    TrackMode::Train => plan_train(ui, pictures, options, interface),
                    _ => {}
                }
            });
        });
    });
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

fn plan_train(ui: &mut Ui, pictures: &Pictures, options: &mut Options, interface: &mut Interface) {
    if let Some(vehicle) = interface.catalogue.show(ui, pictures, TITLE_WIDTH) {
        options.vehicles.extend(vehicle.unit());
    }
    let cars: Vec<_> = options.vehicles.iter().map(|vehicle| Car { id: 0, vehicle, is_turned: false }).collect();
    let consist = Consist {
        name: "Planned",
        cars: &cars,
        scale: PICTURE_SCALE,
        width: ui.min_rect().width().max(PLANNER_WIDTH),
        help: "Klepnutím odebereš",
        marked: None,
        shows_marked: false,
        couplers: None,
    };
    if let Some(Clicked::Car(i)) = consist.show(ui, pictures) {
        take_out(&mut options.vehicles, &cars, i);
    }
    row(ui, 8.0, ROW_HEIGHT, |ui| {
        let right = ui.max_rect().min.x + ui.min_rect().width().max(PLANNER_WIDTH);
        note(ui, &facts_of(options.vehicles.iter().copied()));
        let button = Button::text("ClearTrain", "Vyprázdnit");
        ui.add_space(right - button.width(ui) - ui.next_widget_position().x);
        if button.show(ui).clicked() {
            options.vehicles.clear();
        }
    });
}

/// Removes a vehicle from the plan. A unit goes as a whole.
fn take_out(vehicles: &mut Vec<Vehicle>, cars: &[Car], i: usize) {
    let (mut first, mut last) = (i, i);
    while first > 0 && cars[first - 1].is_joined_to(&cars[first]) {
        first -= 1;
    }
    while last + 1 < cars.len() && cars[last].is_joined_to(&cars[last + 1]) {
        last += 1;
    }
    vehicles.drain(first..=last);
}

/// How long news stay in the bar.
pub const ANNOUNCED_FOR: Duration = Duration::from_secs(5);

#[cfg(test)]
mod tests {
    use super::*;
    use sim::trains::ALL_VEHICLES;

    #[test]
    fn a_unit_is_taken_out_as_a_whole() {
        let unit = ALL_VEHICLES.iter().find(|vehicle| vehicle.unit().len() == 2).expect("there are units");
        let mut vehicles = vec![ALL_VEHICLES[0]];
        vehicles.extend(unit.unit());
        vehicles.extend(unit.unit());
        let cars: Vec<_> = vehicles.iter().map(|vehicle| Car { id: 0, vehicle, is_turned: false }).collect();
        take_out(&mut vehicles, &cars, 2);
        assert_eq!(vehicles.len(), 3);
        assert_eq!(vehicles[1..], unit.unit());
        take_out(&mut vehicles, &cars, 0);
        assert_eq!(vehicles, unit.unit());
    }
}
