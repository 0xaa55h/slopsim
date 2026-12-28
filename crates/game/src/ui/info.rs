//! The window that describes what is selected and lets the player change it.

use super::categories::choose_category;
use super::consist::{Clicked, Consist};
use super::pictures::Pictures;
use super::signal_settings::{name_of_signal, signal_settings};
use super::stations;
use super::theme::{GOING, IVORY, MUTED, STANDING, WAITING, small_font, text_font};
use super::timetables::{choose_timetable, facts_of_run};
use super::widgets::{Button, ROW_HEIGHT, Written, column, cut_text, entry, explain, note, paragraph, row};
use super::window::Window;
use super::{Interface, Popup, loading_caption};
use crate::keys::{Action, Keys};
use crate::tools::{Selection, SignalWish, Tools, TrackMode, Wish, distance, metres};
use bevy_egui::egui::{Color32, Context, Id, Sense, Ui, vec2};
use sim::math::sum;
use sim::signals::{LONGEST_SIGNAL_NAME, SPEED_ON_SIGHT, SignalType, TrackSignal};
use sim::stations::{NamedStation, Platform};
use sim::tracks::Catenary;
use sim::trains::{Car, Fleet, Train, TripKind, find_loading_problem, find_uncoupling_problem, show_minute};
use std::iter;

const WIDTH: f32 = 300.0;
/// Pixels per metre of the vehicles.
const PICTURE_SCALE: f32 = 3.4;
/// A value in the table of a train.
const VALUE_WIDTH: f32 = 180.0;
/// Trains wait for a signal that is at most so many metres ahead.
const WAITS_WITHIN: f32 = 30.0;

pub struct Info<'a> {
    pub pictures: &'a Pictures,
    pub tools: &'a Tools,
    pub fleet: &'a Fleet,
    pub keys: &'a Keys,
    pub wishes: &'a mut Vec<Wish>,
}

impl Info<'_> {
    pub fn show(mut self, ctx: &Context, interface: &mut Interface) {
        let fleet = self.fleet;
        let network = fleet.network();
        let selection = self.tools.selection();
        let station_of = |id: i32| network.stations().get(&id);
        let is_closed = match selection {
            Selection::Nothing => return,
            Selection::Signal(id) => {
                let Some(signal) = network.signals().get(&id) else { return };
                let title = full_name_of(fleet, signal);
                self.window(ctx, &title, |info, ui| info.show_signal(ui, signal, interface))
            }
            Selection::Train(id, car) => {
                let Some(train) = fleet.trains().get(&id) else { return };
                let car = train.cars().iter().position(|each| Some(each.id) == car);
                let is_new = interface.shown != Some(selection);
                self.window(ctx, &fleet.name_of(train), |info, ui| info.show_train(ui, train, car, is_new, interface))
            }
            Selection::Platform(id) => {
                let Some(platform) = network.platforms().get(&id) else { return };
                let Some(station) = station_of(platform.station_id) else { return };
                let Platform { number, width, .. } = platform;
                let facts = format!("{:.0} m, šířka {}. ", platform.length(), metres(*width));
                self.show_station(ctx, station, &format!("Nástupiště {number}"), &facts, interface)
            }
            Selection::Building(id) => {
                let Some(building) = network.buildings().get(&id) else { return };
                let Some(station) = station_of(building.station_id) else { return };
                self.show_station(ctx, station, building.kind.name(), "", interface)
            }
            Selection::Station(id) => {
                let Some(station) = fleet.control().station(id) else { return };
                let title = station.shown_name().to_owned();
                self.window(ctx, &title, |info, ui| {
                    info.show_station_name(
                        ui,
                        id,
                        station.name.as_deref().unwrap_or_default(),
                        stations::WIDTH,
                        interface,
                    );
                    stations::show_facts(ui, fleet, station, info.wishes);
                    let is_open = interface.diagram == Some(id);
                    info.buttons(
                        ui,
                        [
                            info.magnifier("Ukázat stanici na mapě"),
                            (stations::diagram_button(is_open), Wish::ToggleDiagram(id)),
                        ],
                    );
                })
            }
        };
        interface.shown = Some(selection);
        if is_closed {
            self.wishes.push(Wish::Deselect);
        }
    }

    fn window(&mut self, ctx: &Context, title: &str, add: impl FnOnce(&mut Self, &mut Ui)) -> bool {
        let pictures = self.pictures;
        Window { name: "Info", title, is_on_right: true }.show(ctx, pictures, |ui| add(self, ui))
    }

    /// Buttons side by side. Returns the one that was clicked.
    fn buttons<const N: usize>(&mut self, ui: &mut Ui, buttons: [(Button, Wish); N]) {
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            for (button, wish) in buttons {
                if button.show(ui).clicked() {
                    self.wishes.push(wish);
                }
            }
        });
    }

    fn show_signal(&mut self, ui: &mut Ui, signal: &TrackSignal, interface: &mut Interface) {
        let (network, control) = (self.fleet.network(), self.fleet.control());
        if !signal.kind.is_speed_board() && signal.kind != SignalType::EtcsLocation {
            let aspect = control.aspect_of(signal);
            paragraph(ui, &format!("Návěst: {}", aspect.describe()), text_font(), IVORY, WIDTH);
            if aspect.is_repeated() {
                let white = "Bílé světlo: další hlavní návěstidlo je blíž, než je zábrzdná vzdálenost.";
                paragraph(ui, white, small_font(), MUTED, WIDTH);
            }
        }
        self.show_signal_name(ui, signal, interface);
        // Remembers the speed of lights while the player looks at boards.
        let is_same = interface.signal.is_some_and(|(id, wish)| {
            id == signal.id && (wish.kind, wish.speed(), wish.is_hung) == (signal.kind, signal.speed, signal.is_hung)
        });
        let mut wish = interface.signal.filter(|_| is_same).map_or_else(|| SignalWish::of(signal), |(_, wish)| wish);
        let before = wish;
        signal_settings(ui, self.pictures, "Selected", 8, &mut wish);
        if wish != before {
            self.wishes.push(Wish::ChangeSignal { kind: wish.kind, speed: wish.speed(), is_hung: wish.is_hung });
        }
        interface.signal = Some((signal.id, wish));

        let width = ui.min_rect().width().max(WIDTH);
        let is_routed = control.routes().iter().any(|route| {
            let ends_here = |travel| network.signal_at_end(travel).is_some_and(|end| end.id == signal.id);
            route.start_signal == Some(signal.id) || route.path.iter().any(|travel| ends_here(*travel))
        });
        if is_routed {
            let warning = "Vede tudy postavená cesta. Změna typu nebo směru ji může zrušit.";
            paragraph(ui, warning, small_font(), MUTED, width);
        }
        let refusal = interface.refusal(Selection::Signal(signal.id)).map(|(problem, left)| {
            ui.ctx().request_repaint_after(left);
            problem.to_owned()
        });
        if let Some(fault) = refusal.or_else(|| control.find_fault(signal)) {
            paragraph(ui, &fault, text_font(), WAITING, width);
        }
        for warning in control.find_warnings(signal) {
            paragraph(ui, &warning, small_font(), WAITING, width);
        }
        let can_turn = network.can_turn_signal(signal.id);
        let why = if can_turn { "" } else { "Pro opačný směr už tu jedno návěstidlo stojí" };
        self.buttons(
            ui,
            [
                (Button::text("TurnSignal", "Otočit směr").enabled(can_turn).tooltip(why), Wish::TurnSignal),
                (Button::text("RemoveSignal", "Odstranit"), Wish::RemoveSelected),
            ],
        );
    }

    fn show_signal_name(&mut self, ui: &mut Ui, signal: &TrackSignal, interface: &mut Interface) {
        if signal.kind.is_speed_board() {
            return;
        }
        let name = self.fleet.control().names().signal(signal.id).unwrap_or_default();
        // While the player writes, the old name must not come back.
        let is_writing = ui.memory(|memory| memory.has_focus(Id::new("SignalName")));
        if !is_writing || interface.signal_name.as_ref().is_none_or(|(id, _)| *id != signal.id) {
            interface.signal_name = Some((signal.id, name.to_owned()));
        }
        let Some((id, name)) = &mut interface.signal_name else { return };
        let written = entry(ui, "SignalName", name, "Název podle místa", LONGEST_SIGNAL_NAME, WIDTH);
        let rect = ui.min_rect();
        let line = bevy_egui::egui::Rect::from_min_max(rect.left_bottom() - vec2(0.0, ROW_HEIGHT), rect.max);
        let over = ui.interact(line, Id::new("SignalNameHelp"), Sense::HOVER);
        explain(&over, "Název návěstidla. Přepiš a potvrď Enterem, prázdný vrátí název podle místa");
        // Without a change it still goes by its place.
        let is_new = self.fleet.control().names().signal(*id).unwrap_or_default() != name.trim();
        if !matches!(written, Written::Not) && is_new {
            self.wishes.push(Wish::NameSignal(*id, name.trim().to_owned()));
        }
    }

    fn show_train(&mut self, ui: &mut Ui, train: &Train, car: Option<usize>, is_new: bool, interface: &mut Interface) {
        let fleet = self.fleet;
        if is_new {
            interface.popup = interface.popup.filter(|popup| matches!(popup, Popup::Menu(_)));
        }
        let (state, color) = state_of(fleet, train, fleet.distance_left(train));
        paragraph(ui, &state, text_font(), color, WIDTH);
        let consist = Consist {
            name: "Selected",
            cars: train.cars(),
            scale: PICTURE_SCALE,
            width: WIDTH,
            help: "",
            marked: car,
            shows_marked: is_new,
            couplers: Some(find_uncoupling_problem(train)),
        };
        match consist.show(ui, self.pictures) {
            Some(Clicked::Car(i)) => self.wishes.push(Wish::PickCar(i)),
            Some(Clicked::Coupler(i)) => self.wishes.push(Wish::Uncouple(i)),
            None => {}
        }
        let picked = car.map(|i| &train.cars()[i]);
        if let Some(car) = picked {
            let load = load_of(car).map_or_else(String::new, |load| format!(", {}", begun_small(&load)));
            let text = format!("Vůz {}: {}{load}", car.id, car.vehicle.name());
            let galley = cut_text(ui, &text, small_font(), MUTED, WIDTH);
            let (_, rect) = ui.allocate_space(vec2(WIDTH, galley.size().y.ceil()));
            ui.painter().galley(rect.min, galley, MUTED);
        }
        note(ui, &facts_of(train.cars()));
        self.show_loading(ui, train, picked);
        if train.is_powered() {
            show_table(ui, &statistics_of(train, fleet));
            // Its timetable has a category of its own.
            if fleet.run_of(train).is_none() {
                choose_category(ui, fleet, train, interface, self.wishes);
            }
            choose_timetable(ui, fleet, train, interface, self.wishes);
        }
        if train.trip().is_some_and(sim::trains::Trip::may_call_on) {
            let tooltip = format!(
                "Kolej za návěstidlem je obsazená. Vlak na ni vjede podle rozhledu, nejvýš {SPEED_ON_SIGHT} km/h, a zastaví před stojícími vozy"
            );
            let button = Button::text("CallOnTrain", "Vjezd na přivolávací návěst").tooltip(&tooltip);
            self.buttons(ui, [(button, Wish::CallOn)]);
        }
        let with_letter = |text: &str, action| format!("{text} ({})", self.keys.letter(action));
        let how_to_send = with_letter(
            "Pak klepej na koleje, návěstidla nebo nástupiště, kam má vlak postupně jet",
            Action::Tool(TrackMode::Destination),
        );
        let how_to_couple =
            with_letter("Pak klepni na stojící vozy. Vlak k nim dojede a zapřáhne je", Action::Tool(TrackMode::Couple));
        let how_to_film = with_letter("Sleduj vlak kamerou", Action::Film);
        let errand = |name, text, tooltip, mode| {
            let button = Button::text(name, text).tooltip(tooltip);
            (button.pressed(self.tools.mode() == mode).enabled(train.is_powered()), Wish::Toggle(mode))
        };
        let can_stop = train.trip().is_some_and(|trip| !trip.is_cancelled);
        let stop = Button::text("StopTrain", "Zrušit cestu").tooltip("Vlak zastaví a uvolní postavené cesty");
        let buttons = [
            errand("SendTrain", "Naplánovat cestu", &how_to_send, TrackMode::Destination),
            errand("CoupleTrain", "Zapřáhnout", &how_to_couple, TrackMode::Couple),
            (stop.enabled(can_stop), Wish::StopTrain),
        ];
        self.buttons(ui, buttons);
        self.buttons(
            ui,
            [
                self.magnifier(if car.is_some() { "Ukázat vůz na mapě" } else { "Ukázat vlak na mapě" }),
                (Button::text("FilmTrain", "Filmový pohled").tooltip(&how_to_film), Wish::Film),
                (Button::text("RemoveTrain", "Odstranit"), Wish::RemoveSelected),
            ],
        );
    }

    /// Buttons that load the wagons of a train and empty them, if it has any for goods.
    fn show_loading(&mut self, ui: &mut Ui, train: &Train, picked: Option<&Car>) {
        if train.cars().iter().all(|car| car.vehicle.load.is_none()) {
            return;
        }
        let problem = find_loading_problem(train);
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            if let Some(car) = picked.filter(|car| car.vehicle.load.is_some()) {
                let caption = if car.is_loaded { "Vyložit vůz" } else { "Naložit vůz" };
                let button = Button::text("LoadCar", caption).tooltip(problem.unwrap_or("Jen ten, který je vybraný"));
                if button.enabled(problem.is_none()).show(ui).clicked() {
                    self.wishes.push(Wish::Load(Some(car.id), !car.is_loaded));
                }
            }
            let (is_loading, caption) = loading_caption(train.cars());
            let button = Button::text("LoadTrain", caption).tooltip(problem.unwrap_or("Všechny vozy na náklad"));
            if button.enabled(problem.is_none()).show(ui).clicked() {
                self.wishes.push(Wish::Load(None, is_loading));
            }
        });
    }

    /// `thing` is the platform or building of it that was clicked.
    fn show_station(
        &mut self,
        ctx: &Context,
        station: &NamedStation,
        thing: &str,
        facts: &str,
        interface: &mut Interface,
    ) -> bool {
        let network = self.fleet.network();
        let platforms = network.platforms().values().filter(|platform| platform.station_id == station.id).count();
        let buildings = network.buildings().values().filter(|building| building.station_id == station.id).count();
        let facts = format!("{facts}Ve stanici nástupišť: {platforms}, budov: {buildings}");
        self.window(ctx, &format!("Stanice {}", station.name), |info, ui| {
            paragraph(ui, thing, text_font(), IVORY, WIDTH);
            info.show_station_name(ui, station.id, &station.name, WIDTH, interface);
            note(ui, &facts);
            let open = Button::text("OpenStation", "Otevřít stanici").tooltip("Kolejiště, koleje a vlaky ve stanici");
            info.buttons(
                ui,
                [
                    info.magnifier("Ukázat na mapě"),
                    (open, Wish::ShowStation(station.id)),
                    (Button::text("RemovePlace", "Odstranit"), Wish::RemoveSelected),
                ],
            );
        })
    }

    fn show_station_name(&mut self, ui: &mut Ui, id: i32, name: &str, width: f32, interface: &mut Interface) {
        // While the player writes, the old name must not come back.
        let is_writing = ui.memory(|memory| memory.has_focus(Id::new("StationName")));
        if !is_writing || interface.station.as_ref().is_none_or(|(of, _)| *of != id) {
            interface.station = Some((id, name.to_owned()));
        }
        let Some((id, name)) = &mut interface.station else { return };
        let written = entry(ui, "StationName", name, "Název stanice", NamedStation::LONGEST_NAME, width);
        let rect = ui.min_rect();
        let line = bevy_egui::egui::Rect::from_min_max(rect.left_bottom() - vec2(0.0, ROW_HEIGHT), rect.max);
        let over = ui.interact(line, Id::new("StationNameHelp"), Sense::HOVER);
        explain(&over, "Přepiš a potvrď Enterem. Název se ukáže na cedulích nástupišť i na budově");
        if !matches!(written, Written::Not) {
            self.wishes.push(Wish::RenameStation(*id, name.trim().to_owned()));
        }
    }

    /// Moves the camera to what is selected.
    fn magnifier<'b>(&self, tooltip: &'b str) -> (Button<'b>, Wish) {
        (Button::icon("LookAtSelected", self.pictures.icon("look"), ROW_HEIGHT, tooltip), Wish::LookAtSelected)
    }
}

/// What a train is doing, in a few words, and in the colour a signal would show it.
pub fn state_of(fleet: &Fleet, train: &Train, left: f32) -> (String, Color32) {
    let color = if train.speed() > 0.0 {
        GOING
    } else if train.trip().is_some() || problem_of_run(fleet, train).is_some() {
        WAITING
    } else {
        STANDING
    };
    (describe(fleet, train, left), color)
}

pub fn describe(fleet: &Fleet, train: &Train, left: f32) -> String {
    let speed = (train.speed() * 3.6).round();
    match train.trip() {
        None => match (problem_of_run(fleet, train), fleet.next_stop(train)) {
            (Some(problem), _) => format!("Čeká: {}", begun_small(problem)),
            (None, Some(next)) if next.is_leaving => format!("Odjede v {}", show_minute(next.minute)),
            _ => train.notice().unwrap_or("Stojí").into(),
        },
        Some(trip) if trip.is_cancelled => format!("Zastavuje, {speed} km/h"),
        Some(trip) if train.speed() == 0.0 => match &trip.problem {
            Some(problem) => format!("Čeká{}: {}", place_of_waiting(fleet, train), begun_small(problem)),
            None => "Rozjíždí se".into(),
        },
        Some(trip) if trip.is_shunting => format!("Posunuje, {speed} km/h, do cíle {}", distance(left)),
        Some(_) => format!("{speed} km/h, do cíle {}", distance(left)),
    }
}

/// Why a train cannot go on by its timetable.
fn problem_of_run<'a>(fleet: &'a Fleet, train: &'a Train) -> Option<&'a str> {
    let (_, run, _) = fleet.run_of(train).filter(|(_, run, _)| !run.is_aside && train.trip().is_none())?;
    run.problem.as_deref()
}

/// The signal that a train stands at, if it stands at one.
fn place_of_waiting(fleet: &Fleet, train: &Train) -> String {
    let near = fleet.next_signal(train).filter(|next| next.distance < WAITS_WITHIN);
    let name = near.and_then(|next| fleet.control().names().signal(next.signal.id));
    name.map_or_else(String::new, |name| format!(" u {name}"))
}

/// What kind of signal it is and what it is called.
pub fn full_name_of(fleet: &Fleet, signal: &TrackSignal) -> String {
    let kind = name_of_signal(signal.kind);
    fleet.control().names().signal(signal.id).map_or_else(|| kind.into(), |name| format!("{kind} {name}"))
}

/// For use inside a sentence.
pub fn begun_small(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
}

/// What a wagon carries, or could carry. None if it is not for goods.
pub fn load_of(car: &Car) -> Option<String> {
    let load = car.vehicle.load?;
    Some(if car.is_loaded { format!("Naložený: {}, {} t", load.name, load.mass) } else { "Prázdný".into() })
}

/// Length, weight and top speed of a train.
pub fn facts_of(cars: &[Car]) -> String {
    let Some(speed) = cars.iter().map(|car| car.vehicle.top_speed).min() else { return "Prázdný vlak".into() };
    let length = sum(cars.iter().map(|car| car.vehicle.length));
    let mass = sum(cars.iter().map(Car::mass));
    format!("{length:.0} m, {} t, nejvýš {speed} km/h", mass.round())
}

/// Only what there is something to say about.
fn statistics_of(train: &Train, fleet: &Fleet) -> Vec<(&'static str, String)> {
    let network = fleet.network();
    let left = fleet.distance_left(train);
    let mut facts = facts_of_run(fleet, train);
    facts.push(("Povolená rychlost", format!("{} km/h", train.allowed_speed())));
    let next = fleet.next_signal(train).map_or("Žádná".into(), |next| {
        let aspect = fleet.control().aspect_of(&next.signal).describe();
        let name = fleet.control().names().signal(next.signal.id).map_or_else(String::new, |name| format!("{name}: "));
        format!("{name}{aspect}, {}", distance(next.distance.max(0.0)))
    });
    facts.push(("Další návěst", next));
    if let Some(trip) = train.trip() {
        let destination = &trip.destination;
        let target = destination.couple_to.and_then(|id| fleet.trains().get(&id));
        let end = trip.path.last().and_then(|travel| network.signal_at_end(*travel));
        let place = if let Some(target) = target {
            fleet.name_of(target)
        } else if let Some(number) = destination.platform_number {
            match destination.station_id.and_then(|id| network.stations().get(&id)) {
                Some(station) => format!("{}, nástupiště {number}", station.name),
                None => format!("Nástupiště {number}"),
            }
        } else if destination.node_id.is_none() {
            let track = trip.path.last().and_then(|travel| fleet.control().names().track(travel.segment_id));
            track.map_or_else(|| "Místo na trati".into(), |track| format!("Kolej {track}"))
        } else {
            end.map_or_else(|| "Konec koleje".into(), |end| full_name_of(fleet, end))
        };
        let kind = match (trip.is_shunting, trip.kind) {
            (true, _) => "Posun",
            (false, TripKind::Shunting) => "Vlak, ve stanici cíle posun",
            (false, TripKind::Train) => "Vlak",
        };
        facts.push(("Jízda", kind.into()));
        facts.push(("Cíl", place));
        if !train.orders().is_empty() {
            facts.push(("Další body", train.orders().len().to_string()));
        }
        if train.speed() > 1.0 {
            facts.push(("Dojezd", format!("asi za {}", time(left / train.speed()))));
        }
    }
    if train.driven() > 0.0 {
        facts.push(("Ujeto", format!("{} za {}", distance(train.driven()), time(train.driving_time()))));
    }
    if train.driving_time() > 0.0 {
        let speed = train.driven() / train.driving_time() * 3.6;
        facts.push(("Průměrná rychlost", format!("{speed:.0} km/h")));
    }
    let power = match train.needed_supply() {
        None => "Nafta".into(),
        Some(_) if fleet.has_power(train) => "Z troleje".into(),
        Some(_) if train.speed() > 0.0 => "Sběrač stažený, jede setrvačností".into(),
        Some(supply) => format!("Bez proudu, potřebuje trolej {supply}"),
    };
    facts.push(("Napájení", power));
    facts.push(("Výkon a tah", format!("{:.0} kW, {:.0} kN", train.power(), train.pull())));
    if let Some(step) = train.way().last() {
        let equipment = network.segment(step.travel.segment_id).equipment;
        let wire = if equipment.catenary == Catenary::None { "bez troleje" } else { equipment.catenary.voltage() };
        let etcs = if equipment.etcs { ", ETCS" } else { "" };
        facts.push(("Kolej pod vlakem", format!("{wire}{etcs}")));
    }
    facts
}

fn time(seconds: f32) -> String {
    let whole = seconds.round() as i64;
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    if hours == 0 { format!("{minutes}:{seconds:02}") } else { format!("{hours}:{minutes:02}:{seconds:02}") }
}

fn show_table(ui: &mut Ui, facts: &[(&str, String)]) {
    const GAP: f32 = 12.0;
    let small = |ui: &Ui, text: &str| ui.painter().layout_no_wrap(text.into(), small_font(), MUTED);
    let widest = iter::once(0.0).chain(facts.iter().map(|(name, _)| small(ui, name).size().x)).fold(0.0, f32::max);
    let width = VALUE_WIDTH.max(WIDTH - widest.ceil() - GAP);
    column(ui, 0.0, |ui| {
        for (name, value) in facts {
            let name = small(ui, name);
            // Some aspects have long names.
            let value = ui.painter().layout(value.clone(), text_font(), IVORY, width);
            let (_, rect) = ui.allocate_space(vec2(widest.ceil() + GAP + width, value.size().y.ceil()));
            let middle = ((rect.height() - name.size().y) / 2.0).round();
            ui.painter().galley(rect.min + vec2(0.0, middle), name, MUTED);
            ui.painter().galley(rect.min + vec2(widest.ceil() + GAP, 0.0), value, IVORY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::math::Vec2;
    use sim::tracks::{TrackEquipment, planner};
    use sim::trains::{ALL_VEHICLES, Destination};

    #[test]
    fn times_are_short() {
        assert_eq!(time(59.6), "1:00");
        assert_eq!(time(3725.0), "1:02:05");
        assert_eq!(begun_small("Čeká na cestu"), "čeká na cestu");
    }

    #[test]
    fn trains_wait_at_a_signal_with_a_name() {
        let mut fleet = Fleet::default();
        fleet.edit(|network| {
            let [start, end] = [-900.0, 900.0].map(|x| network.anchor_at(Vec2::new(x, 0.0), 1.0));
            let plan = planner::plan(network, &start, &end, false);
            network.build(start, end, plan.curves, TrackEquipment::default());
            for (x, kind) in [(0.0, SignalType::Exit), (800.0, SignalType::Block)] {
                let anchor = network.anchor_at(Vec2::new(x, 0.0), 1.0);
                network.place_signal(&anchor, 0.0, kind, 0, false);
            }
        });
        let [train, _] = [-300.0, 300.0].map(|x| {
            let place = fleet.network().find(Vec2::new(x, 0.0), 1.0).expect("there is track");
            fleet.place(place, true, &[&sim::trains::KOCOUR]).expect("there is room")
        });
        let end = fleet.network().anchor_at(Vec2::new(800.0, 0.0), 1.0).node_id.expect("a signal is there");
        fleet.send(train, &Destination::joint(end));
        let news = |fleet: &Fleet| describe(fleet, fleet.train(train), 0.0);
        assert!(!news(&fleet).contains(" u "), "it is far from any: {}", news(&fleet));
        for _ in 0..1200 {
            fleet.advance(0.1);
        }
        let exit =
            *fleet.network().signals().values().find(|signal| signal.kind == SignalType::Exit).expect("it is there");
        let name = fleet.control().names().signal(exit.id).expect("it has a name").to_owned();
        assert!(news(&fleet).starts_with(&format!("Čeká u {name}: ")), "{}", news(&fleet));
        assert_eq!(full_name_of(&fleet, &exit), format!("Odjezdové návěstidlo {name}"));
    }

    #[test]
    fn an_empty_train_has_no_facts() {
        assert_eq!(facts_of(&[]), "Prázdný vlak");
        assert!(facts_of(&[Car::new(ALL_VEHICLES[0]), Car::new(ALL_VEHICLES[1])]).ends_with("km/h"));
    }
}
