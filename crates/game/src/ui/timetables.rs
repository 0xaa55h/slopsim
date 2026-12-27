//! The window with the timetables, and what others show of them.

use super::pictures::Pictures;
use super::theme::{GOING, INK, IVORY, MUTED, STANDING, WAITING, bold_font, small_font, text_font};
use super::widgets::{
    Button, ROW_HEIGHT, Style, column, cut_text, field, note, paragraph, row, separator, title, well, width_of,
    wrapped_choice, write,
};
use super::window::Window;
use crate::tools::Wish;
use bevy_egui::egui::{Align2, Color32, Context, ScrollArea, Ui, vec2};
use sim::trains::{Fleet, Role, Timetable, Train, read_minute, show_minute};

const WIDTH: f32 = 436.0;
const LIST_HEIGHT: f32 = 330.0;
const CALLS_HEIGHT: f32 = 230.0;
const TRAINS_HEIGHT: f32 = 66.0;

// The columns of the calls.
const NAME: f32 = 134.0;
const PLATFORM: f32 = 48.0;
const TIME: f32 = 56.0;
const STAY: f32 = 48.0;

/// What the window remembers.
#[derive(Debug, Default)]
pub struct TimetablesWindow {
    pub is_open: bool,
    /// The one whose calls are shown instead of the list.
    pub shown: Option<i32>,
    list: Option<List>,
    /// The name of a line and what is being written in it.
    draft: Option<(String, String)>,
}

/// What there is to choose from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Categories,
    Stations,
}

impl TimetablesWindow {
    pub fn open(&mut self, timetable: Option<i32>) {
        *self = Self { is_open: true, shown: timetable, ..Self::default() };
    }

    fn toggle(&mut self, list: List) {
        self.list = if self.list == Some(list) { None } else { Some(list) };
    }

    /// `collecting` is the timetable that gets the stations that are clicked on the map.
    pub fn show(
        &mut self,
        ctx: &Context,
        pictures: &Pictures,
        fleet: &Fleet,
        collecting: Option<i32>,
        wishes: &mut Vec<Wish>,
    ) {
        let shown = self.shown.and_then(|id| fleet.timetables().get(&id));
        let name = shown.map_or_else(|| "Jízdní řády".to_owned(), |timetable| fleet.name_of_timetable(timetable));
        let window = Window { name: "Timetables", title: &name, is_on_right: false };
        let is_closed = window.show(ctx, pictures, |ui| match shown {
            Some(timetable) => self.show_timetable(ui, pictures, fleet, timetable, collecting, wishes),
            None => self.show_list(ui, fleet, wishes),
        });
        if is_closed {
            wishes.push(Wish::ToggleTimetables);
        }
    }

    fn show_list(&mut self, ui: &mut Ui, fleet: &Fleet, wishes: &mut Vec<Wish>) {
        well(ui, |ui| {
            ui.set_min_size(vec2(WIDTH - 16.0, LIST_HEIGHT));
            let area = ScrollArea::vertical().id_salt("Timetables").auto_shrink(false);
            area.max_height(LIST_HEIGHT).max_width(WIDTH - 16.0).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                column(ui, 1.0, |ui| {
                    for (i, timetable) in fleet.timetables().values().enumerate() {
                        if i > 0 {
                            separator(ui);
                        }
                        if show_row(ui, fleet, timetable) {
                            self.open(Some(timetable.id));
                        }
                    }
                    if fleet.timetables().is_empty() {
                        note(ui, "Zatím žádný jízdní řád. Založ nový, přidej do něj stanice");
                        note(ui, "a v okně vlaku ho dej vlaku, který podle něj má jezdit.");
                    }
                });
            });
        });
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            if Button::text("AddTimetable", "Nový jízdní řád").show(ui).clicked() {
                wishes.push(Wish::AddTimetable);
            }
            let graph =
                Button::text("ShowGraph", "Grafikon").tooltip("Kdy je který vlak kde, podle řádu a ve skutečnosti");
            if graph.show(ui).clicked() {
                wishes.push(Wish::ToggleGraph);
            }
            let button = Button::text("ShowCategories", "Priority").tooltip("Kterým vlakům dávají ostatní přednost");
            if button.show(ui).clicked() {
                wishes.push(Wish::ToggleCategories);
            }
        });
    }

    fn show_timetable(
        &mut self,
        ui: &mut Ui,
        pictures: &Pictures,
        fleet: &Fleet,
        timetable: &Timetable,
        collecting: Option<i32>,
        wishes: &mut Vec<Wish>,
    ) {
        let mut changed = timetable.clone();
        self.show_name(ui, fleet, &mut changed);
        self.show_calls(ui, pictures, fleet, &mut changed);
        let is_collecting = collecting == Some(timetable.id);
        self.offer_stations(ui, fleet, timetable, is_collecting, wishes);
        self.show_repetition(ui, &mut changed);
        if changed != *timetable {
            wishes.push(Wish::ChangeTimetable(changed));
        }

        if let Some((call, problem)) = timetable.find_problem() {
            let place = timetable.calls.get(call).filter(|_| timetable.calls.len() > 1);
            let place = place.map_or_else(String::new, |call| format!("{}: ", name_of(fleet, call.station)));
            paragraph(ui, &format!("{place}{problem}"), text_font(), WAITING, WIDTH);
        } else {
            let turn = timetable.turn();
            if timetable.goes_back
                && let (Some(leaves), Some(ends)) = (timetable.calls.last(), turn.last())
            {
                let (leaves, ends) = (show_minute(leaves.departure), show_minute(ends.arrival));
                let name = name_of(fleet, turn[0].station);
                note(ui, &format!("Zpátky jede v {leaves}, ve stanici {name} je v {ends}"));
            }
            note(ui, &count_trains(fleet, timetable));
            if let Some(next) = timetable.next.and_then(|next| fleet.timetables().get(&next)) {
                note(ui, &format!("Z poslední stanice jede dál jako {}", fleet.name_of_timetable(next)));
            }
        }
        show_trains(ui, fleet, timetable, wishes);
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            if Button::text("ShowTimetables", "Všechny řády").show(ui).clicked() {
                self.open(None);
                wishes.push(Wish::CollectCalls(None));
            }
            let tooltip = "Časy podle délky cesty, rychlostí a vlaku. Zachová první odjezd a délku pobytů";
            let estimate = Button::text("EstimateTimes", "Dopočítat časy").tooltip(tooltip);
            if estimate.enabled(timetable.calls.len() > 1).show(ui).clicked() {
                wishes.push(Wish::EstimateTimes(timetable.id));
            }
            let remove = Button::text("RemoveTimetable", "Odstranit").tooltip("Vlaky zůstanou, jen bez jízdního řádu");
            if remove.show(ui).clicked() {
                wishes.push(Wish::RemoveTimetable(timetable.id));
            }
        });
    }

    /// Its category and its number.
    fn show_name(&mut self, ui: &mut Ui, fleet: &Fleet, timetable: &mut Timetable) {
        let categories = fleet.categories();
        let name = categories.get(timetable.category).map_or("", |category| &category.name);
        row(ui, 6.0, ROW_HEIGHT, |ui| {
            let caption = format!("Kategorie: {name}");
            let button = Button::text("TimetableCategory", &caption).tooltip("Určuje, kdo má přednost");
            if button.pressed(self.list == Some(List::Categories)).show(ui).clicked() {
                self.toggle(List::Categories);
            }
            title(ui, "Číslo vlaku", 66.0);
            let number = timetable.number.to_string();
            let written = field(ui, "TimetableNumber", &number, "", 6, 70.0, &mut self.draft);
            timetable.number = written.and_then(|text| read_number(&text)).unwrap_or(timetable.number);
        });
        if self.list == Some(List::Categories) {
            let given = categories.all().iter().filter(|category| category.role != Some(Role::Shunting));
            let all: Vec<(i32, &str)> = given.map(|category| (category.id, category.name.as_str())).collect();
            if let Some(id) = wrapped_choice(ui, "TimetableGive", &all, Some(timetable.category), WIDTH) {
                timetable.category = id;
                self.list = None;
            }
        }
    }

    fn show_calls(&mut self, ui: &mut Ui, pictures: &Pictures, fleet: &Fleet, timetable: &mut Timetable) {
        well(ui, |ui| {
            ui.set_min_width(WIDTH - 16.0);
            row(ui, 2.0, 18.0, |ui| {
                for (text, width) in
                    [("Stanice", NAME), ("Nást.", PLATFORM), ("Příjezd", TIME), ("Odjezd", TIME), ("Stojí s", STAY)]
                {
                    let (_, rect) = ui.allocate_space(vec2(width, 18.0));
                    write(ui, rect, Align2::LEFT_CENTER, text, small_font(), MUTED);
                }
            });
            if timetable.calls.is_empty() {
                note(ui, "Přidej první stanici");
            }
            let area = ScrollArea::vertical().id_salt("Calls").auto_shrink([false, true]);
            area.max_height(CALLS_HEIGHT).max_width(WIDTH - 16.0).show(ui, |ui| {
                column(ui, 2.0, |ui| {
                    let mut action = None;
                    for i in 0..timetable.calls.len() {
                        action = self.show_call(ui, pictures, fleet, timetable, i).or(action);
                    }
                    match action {
                        Some((i, true)) => timetable.move_up(i),
                        Some((i, false)) => _ = timetable.calls.remove(i),
                        None => {}
                    }
                });
            });
        });
    }

    /// Returns its index if it is to be moved up, or else to be removed.
    fn show_call(
        &mut self,
        ui: &mut Ui,
        pictures: &Pictures,
        fleet: &Fleet,
        timetable: &mut Timetable,
        i: usize,
    ) -> Option<(usize, bool)> {
        let call = timetable.calls[i];
        let is_last = i + 1 == timetable.calls.len();
        let leaves = !is_last || timetable.goes_back || i == 0;
        let mut action = None;
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            let (_, rect) = ui.allocate_space(vec2(NAME, ROW_HEIGHT));
            let name = cut_text(ui, name_of(fleet, call.station), text_font(), IVORY, NAME - 4.0);
            ui.painter().galley(Align2::LEFT_CENTER.align_size_within_rect(name.size(), rect).min.round(), name, IVORY);

            let platforms = platforms_of(fleet, call.station);
            let caption = call.platform.map_or("vše".into(), |number| number.to_string());
            let key = format!("CallPlatform{i}");
            let tooltip = "Nástupiště. Klepnutím vybereš další, „vše“ je kterékoli volné";
            let button = Button::text(&key, &caption).tooltip(tooltip).enabled(!platforms.is_empty());
            let (_, rect) = ui.allocate_space(vec2(PLATFORM, ROW_HEIGHT));
            if button.show_at(ui, rect).clicked() {
                timetable.calls[i].platform = match call.platform {
                    None => platforms.first().copied(),
                    Some(number) => platforms.iter().copied().find(|other| *other > number),
                };
            }

            let mut time = |ui: &mut Ui, key: &str, minute: i64, is_shown: bool| {
                if !is_shown {
                    ui.allocate_space(vec2(TIME, ROW_HEIGHT));
                    return None;
                }
                let written = field(ui, &format!("{key}{i}"), &show_minute(minute), "", 5, TIME, &mut self.draft)?;
                read_minute(&written)
            };
            if let Some(minute) = time(ui, "Arrival", call.arrival, i > 0) {
                timetable.set_arrival(i, minute);
            }
            if let Some(minute) = time(ui, "Departure", call.departure, leaves) {
                timetable.set_departure(i, minute);
            }
            if leaves {
                let written = field(ui, &format!("Stay{i}"), &call.stay.to_string(), "", 4, STAY, &mut self.draft);
                if let Some(stay) = written.and_then(|text| read_number(&text)) {
                    timetable.calls[i].stay = stay.into();
                }
            } else {
                ui.allocate_space(vec2(STAY, ROW_HEIGHT));
            }
            let names = [format!("CallUp{i}"), format!("RemoveCall{i}")];
            let icon = |name, icon: &str, tooltip| {
                Button::icon(name, pictures.icon(icon), ROW_HEIGHT, tooltip).icon_size(12.0)
            };
            if icon(&names[0], "up", "Posunout před předchozí stanici").enabled(i > 0).show(ui).clicked() {
                action = Some((i, true));
            }
            if icon(&names[1], "remove", "Odebrat stanici").show(ui).clicked() {
                action = Some((i, false));
            }
        });
        if let Some(engine) = call.engine {
            row(ui, 2.0, 18.0, |ui| {
                let (_, rect) = ui.allocate_space(vec2(WIDTH - 60.0, 18.0));
                let text = format!("odsud s lokomotivou {}", engine.vehicle().class);
                write(ui, rect, Align2::LEFT_CENTER, &text, small_font(), MUTED);
                let key = format!("KeepEngine{i}");
                let tooltip = "Neměnit tu lokomotivu";
                if Button::icon(&key, pictures.icon("remove"), 18.0, tooltip).icon_size(10.0).show(ui).clicked() {
                    timetable.calls[i].engine = None;
                }
            });
        }
        action
    }

    fn offer_stations(
        &mut self,
        ui: &mut Ui,
        fleet: &Fleet,
        timetable: &Timetable,
        is_collecting: bool,
        wishes: &mut Vec<Wish>,
    ) {
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            title(ui, "Přidat stanici", 84.0);
            let tooltip = "Pak klepej na stanice v pořadí, v jakém jimi vlak jede. Skončíš pravým tlačítkem nebo Esc";
            let on_map = Button::text("CollectCalls", "Klepnutím na mapě").tooltip(tooltip).pressed(is_collecting);
            if on_map.show(ui).clicked() {
                wishes.push(Wish::CollectCalls((!is_collecting).then_some(timetable.id)));
            }
            let is_open = self.list == Some(List::Stations);
            if Button::text("ListStations", "Ze seznamu").pressed(is_open).show(ui).clicked() {
                self.toggle(List::Stations);
            }
        });
        if self.list == Some(List::Stations) {
            let stations = fleet.network().stations().values();
            let served = stations.filter(|station| fleet.control().station(station.id).is_some());
            let mut all: Vec<(i32, &str)> = served.map(|station| (station.id, station.name.as_str())).collect();
            let beyond = fleet.control().stations().iter().filter(|station| station.is_beyond);
            all.extend(beyond.map(|station| (station.id, station.shown_name())));
            all.sort_by_key(|(_, name)| *name);
            if all.is_empty() {
                note(ui, "Žádná stanice s nástupištěm nebo budovou na mapě není.");
            }
            if let Some(id) = wrapped_choice(ui, "AddCall", &all, None, WIDTH) {
                wishes.push(Wish::AddCall(timetable.id, id));
            }
        }
    }

    fn show_repetition(&mut self, ui: &mut Ui, timetable: &mut Timetable) {
        row(ui, 6.0, ROW_HEIGHT, |ui| {
            title(ui, "Jezdí každých", 78.0);
            let every = timetable.every.map_or_else(String::new, |every| every.to_string());
            if let Some(text) = field(ui, "TimetableEvery", &every, "den", 4, 52.0, &mut self.draft) {
                timetable.every = read_number(&text).filter(|minutes| *minutes > 0).map(i64::from);
            }
            title(ui, if timetable.every.is_some() { "minut" } else { "(prázdné: jednou denně)" }, 138.0);
            let tooltip = "Z poslední stanice jede stejnou cestou zpátky do první";
            let back = Button::text("GoesBack", "Vrací se zpátky").tooltip(tooltip).pressed(timetable.goes_back);
            if back.show(ui).clicked() {
                timetable.goes_back = !timetable.goes_back;
            }
        });
    }
}

fn read_number(text: &str) -> Option<i32> {
    text.trim().parse().ok().filter(|number| *number >= 0)
}

fn name_of(fleet: &Fleet, station: i32) -> &str {
    fleet.station_named(station).unwrap_or("Zrušená stanice")
}

/// The numbers of its platforms, the smallest first.
fn platforms_of(fleet: &Fleet, station: i32) -> Vec<i32> {
    let platforms = fleet.network().platforms().values().filter(|platform| platform.station_id == station);
    let mut numbers: Vec<i32> = platforms.map(|platform| platform.number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

/// Czech has another form for two to four, and one for more.
fn count_trains(fleet: &Fleet, timetable: &Timetable) -> String {
    let there = fleet.trains_of(timetable.id).count();
    if !timetable.vehicles.is_empty() {
        return format!("Vlaky samy přijíždějí z tunelu, teď jich jede: {there}");
    }
    let needed = timetable.trains_needed();
    format!("Potřebných vlaků: {needed}, přidělených: {there}")
}

fn show_row(ui: &mut Ui, fleet: &Fleet, timetable: &Timetable) -> bool {
    const HEIGHT: f32 = 42.0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let key = format!("Timetable{}", timetable.id);
    let button = Button::new(&key, rect.size()).style(Style::Row).tooltip("Klepnutím otevřeš jeho stanice a časy");
    let response = button.show_at(ui, rect);
    let is_light = response.is_pointer_button_down_on();
    let (ink, faint) = if is_light { (INK, INK) } else { (IVORY, MUTED) };
    let room = rect.shrink2(vec2(6.0, 3.0));
    let (upper, lower) = room.split_top_bottom_at_y(room.center().y);

    let (state, color) = match timetable.find_problem() {
        Some(_) => ("Není hotový".to_owned(), WAITING),
        None if !timetable.vehicles.is_empty() => match fleet.trains_of(timetable.id).count() {
            0 => ("Přijede tunelem".to_owned(), MUTED),
            there => (format!("Vlaků: {there}"), GOING),
        },
        None => {
            let (there, needed) = (fleet.trains_of(timetable.id).count(), timetable.trains_needed());
            let before = fleet.timetables().values().find(|other| other.next == Some(timetable.id));
            match before.filter(|_| there == 0) {
                Some(before) => (format!("Naváže na {}", fleet.name_of_timetable(before)), MUTED),
                None => (format!("Vlaků: {there} z {needed}"), if there == 0 { STANDING } else { GOING }),
            }
        }
    };
    let color = if is_light { INK } else { color };
    write(ui, upper, Align2::RIGHT_CENTER, &state, text_font(), color);
    let name = fleet.name_of_timetable(timetable);
    write(ui, upper, Align2::LEFT_CENTER, &name, bold_font(), ink);
    let how_often = timetable.every.map_or_else(|| "jednou denně".into(), |every| format!("po {every} min"));
    write(ui, lower, Align2::RIGHT_CENTER, &how_often, small_font(), faint);
    let way = match &timetable.calls[..] {
        [] => "Bez stanic".into(),
        [only] => name_of(fleet, only.station).to_owned(),
        [first, .., last] => {
            let between = if timetable.goes_back { "a zpátky" } else { "" };
            let (from, to) = (name_of(fleet, first.station), name_of(fleet, last.station));
            format!("{} {from} – {to} {between}", show_minute(first.departure))
        }
    };
    let way = cut_text(ui, &way, small_font(), faint, lower.width() - width_of(ui, &how_often) - 10.0);
    ui.painter().galley(Align2::LEFT_CENTER.align_size_within_rect(way.size(), lower).min.round(), way, faint);
    response.clicked()
}

/// Those that run by it.
fn show_trains(ui: &mut Ui, fleet: &Fleet, timetable: &Timetable, wishes: &mut Vec<Wish>) {
    let trains: Vec<&Train> = fleet.trains_of(timetable.id).collect();
    if trains.is_empty() {
        return;
    }
    well(ui, |ui| {
        ui.set_min_width(WIDTH - 16.0);
        let area = ScrollArea::vertical().id_salt("TimetableTrains").auto_shrink([false, true]);
        area.max_height(TRAINS_HEIGHT).max_width(WIDTH - 16.0).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 6.0);
            column(ui, 0.0, |ui| {
                for train in trains {
                    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), 21.0));
                    let key = format!("TimetableTrain{}", train.id());
                    let button = Button::new(&key, rect.size()).style(Style::Row);
                    let response = button.tooltip("Klepnutím vlak vybereš a ukážeš na mapě").show_at(ui, rect);
                    let is_down = response.is_pointer_button_down_on();
                    let ink = |color| if is_down { INK } else { color };
                    let room = rect.shrink2(vec2(4.0, 0.0));
                    let (delay, color) = tell_delay(fleet, train).unwrap_or_default();
                    write(ui, room, Align2::RIGHT_CENTER, &delay, small_font(), ink(color));
                    let (state, color) = super::info::state_of(fleet, train, fleet.distance_left(train));
                    let state = format!("Vlak {}: {}", train.id(), super::begun_small(&state));
                    let state = cut_text(ui, &state, small_font(), ink(color), room.width() - 60.0);
                    let place = Align2::LEFT_CENTER.align_size_within_rect(state.size(), room).min.round();
                    ui.painter().galley(place, state, color);
                    if response.clicked() {
                        wishes.push(Wish::ShowCar(train.id(), train.cars()[0].id));
                    }
                }
            });
        });
    });
}

/// How late a train is, such as "+4 min", and the colour for it. None if it runs by no timetable or is put aside.
pub fn tell_delay(fleet: &Fleet, train: &Train) -> Option<(String, Color32)> {
    let (_, run, _) = fleet.run_of(train)?;
    if run.is_aside {
        return None;
    }
    let minutes = fleet.delay_of(train)? / 60;
    Some(if minutes == 0 { ("včas".into(), GOING) } else { (format!("+{minutes} min"), WAITING) })
}

/// What a train does by its timetable, for the table about it.
pub fn facts_of_run(fleet: &Fleet, train: &Train) -> Vec<(&'static str, String)> {
    if fleet.run_of(train).is_some_and(|(_, run, _)| run.is_aside) {
        return vec![("Jízdní řád", "Odložený, jede, kam řekneš".into())];
    }
    let mut facts = Vec::new();
    if let Some(next) = fleet.next_stop(train) {
        let name = name_of(fleet, next.station);
        let minute = show_minute(next.minute);
        facts.push(if next.is_leaving {
            ("Odjezd", format!("{minute} do stanice {name}"))
        } else {
            ("Příští stanice", format!("{name}, {minute}"))
        });
    }
    facts.extend(
        tell_delay(fleet, train).map(|(delay, _)| ("Zpoždění", if delay == "včas" { "Žádné".into() } else { delay })),
    );
    facts
}

/// The timetable of a train, and all it can be given once that is clicked.
pub fn choose_timetable(
    ui: &mut Ui,
    fleet: &Fleet,
    train: &Train,
    width: f32,
    is_open: &mut bool,
    wishes: &mut Vec<Wish>,
) {
    let run = fleet.run_of(train);
    let own = run.map(|(timetable, ..)| timetable.id);
    let all = fleet.timetables();
    let name = run.map_or_else(|| "žádný".into(), |(timetable, ..)| fleet.name_of_timetable(timetable));
    let caption = format!("Jízdní řád: {name}");
    row(ui, 2.0, ROW_HEIGHT, |ui| {
        let tooltip = if all.is_empty() {
            "Nejdřív nějaký založ, tlačítkem s hodinami dole"
        } else {
            "Podle čeho vlak sám jezdí"
        };
        let button = Button::text("ChooseTimetable", &caption).tooltip(tooltip).enabled(!all.is_empty());
        if button.pressed(*is_open).show(ui).clicked() {
            *is_open = !*is_open;
        }
        if let Some(id) = own
            && Button::text("OpenTimetable", "Otevřít").show(ui).clicked()
        {
            wishes.push(Wish::OpenTimetable(id));
        }
    });
    if run.is_some_and(|(_, run, _)| run.is_aside) {
        let button = Button::text("ResumeTimetable", "Pokračovat podle řádu");
        if button.tooltip("Vlak zruší svou cestu a jede do příští stanice").show(ui).clicked() {
            wishes.push(Wish::ResumeTimetable);
        }
    }
    if *is_open && !all.is_empty() {
        let names: Vec<_> = all.values().map(|timetable| (timetable.id, fleet.name_of_timetable(timetable))).collect();
        let none = [(0, "Žádný")].into_iter();
        let items: Vec<(i32, &str)> = none.chain(names.iter().map(|(id, name)| (*id, name.as_str()))).collect();
        if let Some(id) = wrapped_choice(ui, "Follow", &items, Some(own.unwrap_or(0)), width) {
            wishes.push(Wish::GiveTimetable((id > 0).then_some(id)));
            *is_open = false;
        }
    }
}
