//! The list of stations, and what the window of one shows.

use super::diagram::{middle_of, show_diagram};
use super::info::state_of;
use super::pictures::Pictures;
use super::theme::{GOING, INK, IVORY, MUTED, SUNKEN, WAITING, bold_font, small_font, text_font};
use super::widgets::{Button, Style, column, cut_text, note, separator, well, write};
use super::window::{STRIP_HEIGHT, Window};
use crate::tools::Wish;
use bevy_egui::egui::{Align2, Color32, Context, Id, Rect, ScrollArea, Ui, vec2};
use sim::stations::{StationLayout, StationTrack};
use sim::tracks::Catenary;
use sim::trains::{Departure, Fleet, Train, show_minute};

const LIST_WIDTH: f32 = 372.0;
const LIST_HEIGHT: f32 = 330.0;
/// Of the window of one station.
pub const WIDTH: f32 = 420.0;
/// The diagram in it is as high at most.
const DIAGRAM_HEIGHT: f32 = 170.0;
const TRAINS_HEIGHT: f32 = 66.0;
const DEPARTURES_HEIGHT: f32 = 64.0;
const MOST_DEPARTURES: usize = 10;
const TRACKS_HEIGHT: f32 = 100.0;

/// `marked` is the number of the selected one. Returns whether the window is to be closed.
pub fn show_stations(
    ctx: &Context,
    pictures: &Pictures,
    fleet: &Fleet,
    marked: Option<i32>,
    wishes: &mut Vec<Wish>,
) -> bool {
    let window = Window { name: "Stations", title: "Správce stanic", is_on_right: false };
    window.show(ctx, pictures, |ui| {
        let stations = fleet.control().stations();
        well(ui, |ui| {
            ui.set_min_size(vec2(LIST_WIDTH, LIST_HEIGHT));
            let area = ScrollArea::vertical().id_salt("Stations").auto_shrink(false);
            area.max_height(LIST_HEIGHT).max_width(LIST_WIDTH).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                column(ui, 1.0, |ui| {
                    for (i, station) in stations.iter().enumerate() {
                        if i > 0 {
                            separator(ui);
                        }
                        if show_row(ui, fleet, station, marked == Some(station.id)) {
                            wishes.push(Wish::ShowStation(station.id));
                        }
                    }
                    if stations.is_empty() {
                        note(ui, "Žádná stanice. Vznikne mezi vjezdovými návěstidly nebo");
                        note(ui, "u nástupiště, to bude zastávka.");
                    }
                });
            });
        });
        let stops = stations.iter().filter(|station| station.is_stop).count();
        note(ui, &format!("Na mapě: stanice {}, zastávky {stops}", stations.len() - stops));
    })
}

fn show_row(ui: &mut Ui, fleet: &Fleet, station: &StationLayout, is_marked: bool) -> bool {
    const HEIGHT: f32 = 42.0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let name = format!("Station{}", station.id);
    let tooltip = "Klepnutím ji ukážeš na mapě a otevřeš její okno";
    let button = Button::new(&name, rect.size()).style(Style::Row).pressed(is_marked).tooltip(tooltip);
    let response = button.show_at(ui, rect);
    let is_light = is_marked || response.is_pointer_button_down_on();
    let (ink, faint) = if is_light { (INK, INK) } else { (IVORY, MUTED) };

    let room = rect.shrink2(vec2(6.0, 3.0));
    let (upper, lower) = room.split_top_bottom_at_y(room.center().y);
    let (inside, coming) = trains_of(fleet, station);
    // Wagons without an engine are no trains, as in the bar.
    let count = inside.iter().filter(|train| train.is_powered()).count();
    let (state, color) = match (count, coming.len()) {
        (0, 0) if inside.is_empty() => ("Prázdná".to_owned(), faint),
        (0, 0) => ("Odstavené vozy".to_owned(), faint),
        (inside, 0) => (format!("Vlaků: {inside}"), ink),
        (inside, coming) => (format!("Vlaků: {inside}, přijíždí: {coming}"), if is_light { INK } else { GOING }),
    };
    write(ui, upper, Align2::RIGHT_CENTER, &state, text_font(), color);
    let taken = super::widgets::width_of(ui, &state) + 10.0;
    let title = cut_text(ui, station.shown_name(), bold_font(), ink, upper.width() - taken);
    let place = Align2::LEFT_CENTER.align_size_within_rect(title.size(), upper).min.round();
    ui.painter().galley(place, title, ink);
    let kind = if station.is_stop { "Zastávka" } else { "Stanice" };
    let facts = format!("{kind}, kolejí: {}, nástupišť: {}", station.tracks.len(), station.platforms.len());
    write(ui, lower, Align2::LEFT_CENTER, &facts, small_font(), faint);
    response.clicked()
}

/// Those in it, wagons without an engine as well, and those on their way to it.
fn trains_of<'a>(fleet: &'a Fleet, station: &StationLayout) -> (Vec<&'a Train>, Vec<&'a Train>) {
    let inside = fleet.trains().values().filter(|train| station.holds(train)).collect();
    (inside, fleet.trains().values().filter(|train| station.expects(train)).collect())
}

/// Everything about a station but its name and its buttons.
pub fn show_facts(ui: &mut Ui, fleet: &Fleet, station: &StationLayout, wishes: &mut Vec<Wish>) {
    let kind = if station.is_stop { "Zastávka" } else { "Stanice" };
    let count = |name: &str, count: usize| format!(", {name}: {count}");
    note(
        ui,
        &format!(
            "{kind}, {:.0} m{}{}",
            station.length,
            count("kolejí", station.tracks.len()),
            count("výhybek", station.switches)
        ),
    );
    let things =
        [("Návěstidel", station.signals), ("nástupišť", station.platforms.len()), ("budov", station.buildings.len())];
    note(ui, &things.map(|(name, count)| format!("{name}: {count}")).join(", "));

    let size = station.diagram.size;
    if size.x > 0.0 {
        let scale = (WIDTH / size.x).min(DIAGRAM_HEIGHT / size.y).min(1.0);
        let (_, rect) = ui.allocate_space(vec2(WIDTH, (size.y * scale).max(40.0)));
        ui.painter().add(super::theme::Face::sunken(SUNKEN).shape(rect));
        let inner = Rect::from_center_size(rect.center(), vec2(size.x, size.y) * scale);
        let mut place = ui.new_child(bevy_egui::egui::UiBuilder::new().max_rect(inner));
        show_diagram(&mut place, "SmallDiagram", fleet, station, scale, wishes);
    }

    let departures = fleet.departures(station.id, MOST_DEPARTURES);
    if !departures.is_empty() {
        list(ui, "StationDepartures", DEPARTURES_HEIGHT, |ui| {
            for (i, departure) in departures.iter().enumerate() {
                show_departure(ui, fleet, i, departure, wishes);
            }
        });
    }
    let (inside, coming) = trains_of(fleet, station);
    if !inside.is_empty() || !coming.is_empty() {
        list(ui, "StationTrains", TRAINS_HEIGHT, |ui| {
            for (train, is_coming) in inside.iter().map(|t| (t, false)).chain(coming.iter().map(|t| (t, true))) {
                show_train(ui, fleet, train, is_coming, wishes);
            }
        });
    }
    if !station.tracks.is_empty() {
        list(ui, "StationTracks", TRACKS_HEIGHT, |ui| {
            for track in &station.tracks {
                show_track(ui, fleet, track, wishes);
            }
        });
    }
}

/// Rows in a well, as many as there are or as fit.
fn list(ui: &mut Ui, name: &str, height: f32, add: impl FnOnce(&mut Ui)) {
    well(ui, |ui| {
        ui.set_min_width(WIDTH - 16.0);
        let area = ScrollArea::vertical().id_salt(name).auto_shrink([false, true]);
        area.max_height(height).max_width(WIDTH - 16.0).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 6.0);
            column(ui, 0.0, add);
        });
    });
}

const LINE: f32 = 21.0;

/// A line that can be clicked, and the colour to write on it with instead of another one.
fn line(ui: &mut Ui, name: &str, tooltip: &str) -> (Rect, bool, impl Fn(Color32) -> Color32 + use<>) {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), LINE));
    let button = Button::new(name, rect.size()).style(Style::Row).tooltip(tooltip);
    let response = button.show_at(ui, rect);
    let is_down = response.is_pointer_button_down_on();
    (rect.shrink2(vec2(4.0, 0.0)), response.clicked(), move |color| if is_down { INK } else { color })
}

/// When, which train, where to, from which platform, and how late.
fn show_departure(ui: &mut Ui, fleet: &Fleet, i: usize, departure: &Departure, wishes: &mut Vec<Wish>) {
    const PLACES: [f32; 3] = [44.0, 130.0, 290.0];
    let name = format!("StationDeparture{i}");
    let tooltip = if departure.train.is_some() { "Klepnutím vlak vybereš a ukážeš na mapě" } else { "" };
    let (rect, is_clicked, ink) = line(ui, &name, tooltip);
    let from = |x: f32| Rect::from_min_max(rect.min + vec2(x, 0.0), rect.max);
    let train = &fleet.timetables()[&departure.timetable];
    let to = fleet.station_named(departure.to).unwrap_or_default();
    write(ui, rect, Align2::LEFT_CENTER, &show_minute(departure.minute), bold_font(), ink(IVORY));
    write(ui, from(PLACES[0]), Align2::LEFT_CENTER, &fleet.name_of_timetable(train), text_font(), ink(IVORY));
    let to = cut_text(ui, to, text_font(), ink(IVORY), PLACES[2] - PLACES[1] - 6.0);
    let place = Align2::LEFT_CENTER.align_size_within_rect(to.size(), from(PLACES[1])).min.round();
    ui.painter().galley(place, to, IVORY);
    if let Some(number) = departure.platform {
        write(ui, from(PLACES[2]), Align2::LEFT_CENTER, &format!("nást. {number}"), small_font(), ink(MUTED));
    }
    let (state, color) = match (departure.train, departure.delay / 60) {
        // Those there are take the later ones as well, if they are enough.
        (None, _) if !train.vehicles.is_empty() => (String::new(), MUTED),
        (None, _) if fleet.trains_of(train.id).count() as i64 >= train.trains_needed() => (String::new(), MUTED),
        (None, _) => ("bez vlaku".into(), MUTED),
        (Some(_), 0) => ("včas".into(), GOING),
        (Some(_), minutes) => (format!("+{minutes} min"), WAITING),
    };
    write(ui, rect, Align2::RIGHT_CENTER, &state, small_font(), ink(color));
    if is_clicked && let Some(train) = departure.train {
        wishes.push(Wish::ShowCar(train, fleet.train(train).cars()[0].id));
    }
}

fn show_train(ui: &mut Ui, fleet: &Fleet, train: &Train, is_coming: bool, wishes: &mut Vec<Wish>) {
    const NAME: f32 = 130.0;
    let name = format!("StationTrain{}", train.id());
    let (rect, is_clicked, ink) = line(ui, &name, "Klepnutím vlak vybereš a ukážeš na mapě");
    let (left, right) = rect.split_left_right_at_x(rect.min.x + NAME);
    let title = cut_text(ui, &fleet.name_of(train), text_font(), ink(IVORY), NAME - 6.0);
    ui.painter().galley(Align2::LEFT_CENTER.align_size_within_rect(title.size(), left).min.round(), title, IVORY);
    let (state, color) = state_of(fleet, train, fleet.distance_left(train));
    let state = if is_coming { format!("Na cestě sem. {state}") } else { state };
    let state = cut_text(ui, &state, small_font(), ink(color), right.width());
    ui.painter().galley(Align2::LEFT_CENTER.align_size_within_rect(state.size(), right).min.round(), state, color);
    if is_clicked {
        wishes.push(Wish::ShowCar(train.id(), train.cars()[0].id));
    }
}

fn show_track(ui: &mut Ui, fleet: &Fleet, track: &StationTrack, wishes: &mut Vec<Wish>) {
    /// Where the length, the wire, the platforms and the state begin.
    const PLACES: [f32; 4] = [44.0, 96.0, 186.0, 256.0];
    let (network, control) = (fleet.network(), fleet.control());
    let name = format!("StationTrack{}", track.name);
    let (rect, is_clicked, ink) = line(ui, &name, "Klepnutím kolej ukážeš na mapě");
    let mut wires: Vec<Catenary> = track.segments.iter().map(|id| network.segment(*id).equipment.catenary).collect();
    wires.dedup();
    let wire = match wires[..] {
        [Catenary::None] => "bez troleje",
        [wire] => wire.voltage(),
        _ => "zčásti trolej",
    };
    let platforms: Vec<_> = track.platforms.iter().map(i32::to_string).collect();
    let platforms = if platforms.is_empty() { String::new() } else { format!("nást. {}", platforms.join(", ")) };
    let on_it = fleet.trains().values().find(|train| train.segments().any(|id| track.segments.contains(&id)));
    let is_routed =
        || control.routes().iter().any(|route| route.path.iter().any(|way| track.segments.contains(&way.segment_id)));
    let (state, color) = match on_it {
        Some(train) => (fleet.name_of(train), WAITING),
        None if track.segments.iter().any(|id| control.is_occupied(*id)) => ("Obsazená".into(), WAITING),
        None if is_routed() => ("Postavená cesta".into(), GOING),
        None => ("Volná".into(), MUTED),
    };
    let from = |x: f32| Rect::from_min_max(rect.min + vec2(x, 0.0), rect.max);
    write(ui, rect, Align2::LEFT_CENTER, &track.name, bold_font(), ink(IVORY));
    write(ui, from(PLACES[0]), Align2::LEFT_CENTER, &format!("{:.0} m", track.length), small_font(), ink(MUTED));
    write(ui, from(PLACES[1]), Align2::LEFT_CENTER, wire, small_font(), ink(MUTED));
    write(ui, from(PLACES[2]), Align2::LEFT_CENTER, &platforms, small_font(), ink(MUTED));
    let state = cut_text(ui, &state, small_font(), ink(color), rect.width() - PLACES[3]);
    let place = Align2::LEFT_CENTER.align_size_within_rect(state.size(), from(PLACES[3])).min.round();
    ui.painter().galley(place, state, color);
    if is_clicked {
        wishes.push(Wish::ShowTrack(track.segments[track.segments.len() / 2]));
    }
}

/// The diagram in a window of its own, as large as the screen lets it be. Returns whether that is to be closed.
pub fn show_large_diagram(
    ctx: &Context,
    pictures: &Pictures,
    fleet: &Fleet,
    station: &StationLayout,
    wishes: &mut Vec<Wish>,
) -> bool {
    const LEAST_SCALE: f32 = 0.7;
    let title = format!("Kolejiště {}", station.shown_name());
    let window = Window { name: "Diagram", title: &title, is_on_right: false };
    window.show(ctx, pictures, |ui| {
        let screen = ctx.content_rect().size();
        let room = vec2(screen.x - 60.0, screen.y - STRIP_HEIGHT - 100.0).max(vec2(200.0, 120.0));
        let size = vec2(station.diagram.size.x, station.diagram.size.y);
        let scale = (room.x / size.x).min(room.y / size.y).clamp(LEAST_SCALE, 1.3);
        well(ui, |ui| {
            let area = ScrollArea::both().id_salt("Diagram").max_width(room.x).max_height(room.y);
            // It opens where the numbered tracks are.
            let shown = Id::new("DiagramOf");
            let is_new = ctx.data(|data| data.get_temp::<i32>(shown)) != Some(station.id);
            ctx.data_mut(|data| data.insert_temp(shown, station.id));
            let middle = middle_of(station) * scale;
            let area = if is_new { area.scroll_offset((middle - room / 2.0).max(vec2(0.0, 0.0))) } else { area };
            area.show(ui, |ui| show_diagram(ui, "LargeDiagram", fleet, station, scale, wishes));
        });
        note(ui, "Červená: obsazeno, zelená: postavená cesta. Klepni na návěstidlo, vlak nebo kolej.");
    })
}

pub fn diagram_button(is_open: bool) -> Button<'static> {
    Button::text("ShowDiagram", "Velké kolejiště").tooltip("Kolejiště ve vlastním okně").pressed(is_open)
}
