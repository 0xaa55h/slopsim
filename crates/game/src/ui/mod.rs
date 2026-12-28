//! The interface: a strip along the top of the screen with menus and a line that says what goes on, a
//! tray under it with what the chosen tool offers, windows for what is selected, for all vehicles and
//! for saved games, and a hint at the cursor.

mod catalogue;
mod categories;
mod consist;
mod diagram;
mod film;
mod graph;
mod info;
mod menu;
mod offers;
mod picker;
mod pictures;
mod roster;
mod saves;
mod signal_settings;
mod stations;
mod strip;
mod theme;
mod timetables;
mod tray;
mod widgets;
mod window;

pub use info::{begun_small, full_name_of};
pub use menu::{Menu, MenuWish};
pub use saves::SavesWindow;
pub use widgets::PICTURE_HEIGHT;

use crate::clock::Clock;
use crate::film::Film;
use crate::railway::Railway;
use crate::redraw::{NextFrame, set_alarm};
use crate::settings::Settings;
use crate::terrain::Terrain;
use crate::tools::{Hint, Numbers, Selection, SignalWish, Tools, TrackMode, Wish, Wishes};
use bevy::asset::AssetEventSystems;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RequestRedraw, WindowResizeConstraints};
use bevy_egui::egui::{Context, Id, LayerId, Order, Rect, Ui, vec2};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass, egui};
use catalogue::Catalogue;
use graph::GraphWindow;
use info::Info;
use picker::{Picked, Picker};
use pictures::Pictures;
use sim::trains::Car;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use strip::Strip;
use theme::{Face, IVORY, PLATE, text_font};
use timetables::TimetablesWindow;
use widgets::Button;

/// The interface keeps its size in pixels, so both windows have to fit side by side.
const LEAST_WINDOW: Vec2 = Vec2::new(820.0, 500.0);
/// How long the window says why something was refused.
const REFUSED_FOR: Duration = Duration::from_secs(6);

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .init_resource::<Interface>()
            .init_resource::<Alarm>()
            .add_systems(Startup, (pictures::load, limit_window))
            .add_systems(EguiPrimaryContextPass, draw)
            .add_systems(Last, wake.before(set_alarm))
            // Otherwise the graphics card gets new letters a frame late, and there might not be another one.
            .configure_sets(PostUpdate, EguiPostUpdateSet::PostProcessOutput.before(AssetEventSystems));
    }
}

fn limit_window(window: Option<Single<&mut Window, With<PrimaryWindow>>>) {
    if let Some(mut window) = window {
        window.resize_constraints = WindowResizeConstraints {
            min_width: LEAST_WINDOW.x,
            min_height: LEAST_WINDOW.y,
            ..window.resize_constraints
        };
    }
}

/// What opens over everything else, until something in it or beside it is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Popup {
    /// One of those in the strip.
    Menu(usize),
    /// Those that the selected train can be given.
    Categories,
    Timetables,
}

/// What the interface remembers.
#[derive(Resource, Debug, Default)]
pub struct Interface {
    is_roster_open: bool,
    is_list_of_stations_open: bool,
    is_list_of_categories_open: bool,
    /// The line of a category and its name as it is being written, and that of a new one.
    category: Option<(String, String)>,
    new_category: String,
    popup: Option<Popup>,
    /// It was opened in this frame, and whether what it belongs to is still shown.
    is_popup_new: bool,
    is_popup_shown: bool,
    /// What is being looked for in it.
    search: String,
    timetables: TimetablesWindow,
    graph: GraphWindow,
    /// The station whose large diagram is shown.
    diagram: Option<i32>,
    filter: usize,
    pub saves: Option<SavesWindow>,
    /// While it is there, nothing else is.
    pub menu: Option<Menu>,
    catalogue: Catalogue,
    /// News for the strip, until when, and the tool that was chosen then: the help of another one
    /// is more important.
    news: Option<(String, Instant, TrackMode)>,
    /// Why the selected thing cannot be changed, and until when to say so.
    refusal: Option<(String, Instant, Selection)>,
    /// What was described in the last frame.
    shown: Option<Selection>,
    /// The signal described last, and what the player has chosen for it.
    signal: Option<(i32, SignalWish)>,
    /// The number of a station and its name as it is being written.
    station: Option<(i32, String)>,
    /// The same for a signal.
    signal_name: Option<(i32, String)>,
}

impl Interface {
    fn toggle_popup(&mut self, popup: Popup) {
        self.popup = if self.popup == Some(popup) { None } else { Some(popup) };
        self.is_popup_new = true;
        self.search.clear();
    }

    /// A button that opens a list of things. Returns the one that is chosen.
    fn choose(
        &mut self,
        ui: &mut Ui,
        button: Button,
        popup: Popup,
        key: &'static str,
        items: &[(i32, &str)],
        chosen: i32,
    ) -> Option<i32> {
        let is_open = self.popup == Some(popup);
        self.is_popup_shown |= is_open;
        let response = button.pressed(is_open).show(ui);
        if response.clicked() {
            self.toggle_popup(popup);
            self.is_popup_shown = true;
            return None;
        }
        if !is_open {
            return None;
        }
        let picker = Picker { key, items, chosen, is_new: &mut self.is_popup_new };
        let picked = picker.show(ui, response.rect, &mut self.search);
        if !matches!(picked, Picked::Nothing) {
            self.popup = None;
        }
        if let Picked::Item(id) = picked { Some(id) } else { None }
    }

    /// Closes an open menu or list. Tells whether there was one.
    pub fn close_popups(&mut self) -> bool {
        self.popup.take().is_some()
    }

    pub fn toggle_roster(&mut self) {
        self.is_roster_open = !self.is_roster_open;
        self.is_list_of_categories_open = false;
        self.timetables.is_open = false;
    }

    /// Its button is in the list of timetables, in the place of which it opens.
    pub fn toggle_categories(&mut self) {
        self.is_list_of_categories_open = !self.is_list_of_categories_open;
        self.is_roster_open = false;
        self.timetables.is_open = false;
    }

    pub fn toggle_timetables(&mut self) {
        if self.timetables.is_open {
            self.timetables.is_open = false;
        } else {
            self.open_timetables(None);
        }
    }

    /// Shows the list, or one of them.
    pub fn open_timetables(&mut self, timetable: Option<i32>) {
        self.timetables.open(timetable);
        self.is_roster_open = false;
        self.is_list_of_categories_open = false;
    }

    /// The train graph takes the place of the list, where its button is.
    pub fn toggle_graph(&mut self) {
        self.graph.is_open = !self.graph.is_open;
        self.timetables.is_open = false;
    }

    pub fn is_graph_open(&self) -> bool {
        self.graph.is_open
    }

    /// The timetable that can be changed now.
    pub fn open_timetable(&self) -> Option<i32> {
        self.timetables.shown.filter(|_| self.timetables.is_open)
    }

    pub fn toggle_stations(&mut self) {
        self.is_list_of_stations_open = !self.is_list_of_stations_open;
    }

    pub fn is_list_of_stations_open(&self) -> bool {
        self.is_list_of_stations_open
    }

    pub fn toggle_diagram(&mut self, station: i32) {
        self.diagram = if self.diagram == Some(station) { None } else { Some(station) };
    }

    /// Closes every window that is not about what is selected. Tells whether there was one.
    pub fn close_windows(&mut self) -> bool {
        let was_open = self.is_roster_open
            || self.is_list_of_stations_open
            || self.is_list_of_categories_open
            || self.timetables.is_open
            || self.graph.is_open
            || self.diagram.is_some()
            || self.is_saving();
        (self.is_roster_open, self.is_list_of_stations_open, self.diagram, self.saves) = (false, false, None, None);
        (self.is_list_of_categories_open, self.timetables.is_open, self.graph.is_open) = (false, false, false);
        was_open
    }

    /// Forgets everything about the game before this one.
    pub fn begin_anew(&mut self) {
        *self = Self { catalogue: std::mem::take(&mut self.catalogue), ..Self::default() };
    }

    pub fn is_saving(&self) -> bool {
        self.saves.is_some()
    }

    /// Tells the player why something cannot be done to what is selected.
    pub fn refuse(&mut self, problem: String, selection: Selection) {
        self.refusal = Some((problem, Instant::now() + REFUSED_FOR, selection));
    }

    /// Shows some news in the strip for a while.
    pub fn announce(&mut self, news: String, mode: TrackMode) {
        self.news = Some((news, Instant::now() + strip::ANNOUNCED_FOR, mode));
    }

    /// What is new, and for how long it is still to be shown.
    fn news(&mut self, mode: TrackMode) -> Option<(&str, Duration)> {
        self.news.take_if(|(_, until, of)| *until <= Instant::now() || *of != mode);
        self.news.as_ref().map(|(news, until, _)| (news.as_str(), *until - Instant::now()))
    }

    fn refusal(&mut self, selection: Selection) -> Option<(&str, Duration)> {
        self.refusal.take_if(|(_, until, of)| *until <= Instant::now() || *of != selection);
        self.refusal.as_ref().map(|(problem, until, _)| (problem.as_str(), *until - Instant::now()))
    }
}

/// When the interface wants to be drawn again, though nothing happens: to show a tooltip or let the
/// caret blink.
#[derive(Resource, Clone, Default)]
struct Alarm(Arc<Mutex<Option<Instant>>>);

impl Alarm {
    fn set(&self, wait: Duration) {
        // Those that are not needed are set for the end of time.
        if let Some(at) = Instant::now().checked_add(wait) {
            let mut alarm = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            *alarm = Some(alarm.map_or(at, |earlier| earlier.min(at)));
        }
    }
}

fn wake(alarm: Res<Alarm>, mut next_frame: ResMut<NextFrame>, mut redraw: MessageWriter<RequestRedraw>) {
    let mut alarm = alarm.0.lock().unwrap_or_else(PoisonError::into_inner);
    if alarm.take_if(|at| *at <= Instant::now()).is_some() {
        redraw.write(RequestRedraw);
    } else if let Some(at) = *alarm {
        next_frame.within((at - Instant::now()).as_secs_f32());
    }
}

fn draw(
    mut contexts: EguiContexts,
    pictures: Res<Pictures>,
    railway: Res<Railway>,
    clock: Res<Clock>,
    (hint, numbers, film, terrain): (Res<Hint>, Res<Numbers>, Res<Film>, Res<Terrain>),
    alarm: Res<Alarm>,
    mut settings: ResMut<Settings>,
    mut tools: ResMut<Tools>,
    mut interface: ResMut<Interface>,
    mut wishes: ResMut<Wishes>,
    mut is_set_up: Local<bool>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    // There is none before there is a camera.
    let Ok(ctx) = contexts.ctx_mut() else { return };
    if !std::mem::replace(&mut *is_set_up, true) {
        theme::set_up(ctx);
        let alarm = alarm.clone();
        ctx.set_request_repaint_callback(move |info| alarm.set(info.delay));
        redraw.write(RequestRedraw);
        // The fonts are there from the next frame on.
        return;
    }
    let interface = &mut *interface;
    let fleet = &railway.fleet;
    let mut wanted = Vec::new();
    if interface.menu.is_some() || film.is_on() {
        interface.popup = None;
    }
    if let Some(menu) = &mut interface.menu {
        let mut chosen = settings.clone();
        menu.show(ctx, &pictures, &mut chosen, &mut interface.saves, &mut wanted);
        if settings.set_if_neq(chosen) {
            redraw.write(RequestRedraw);
        }
        if !wanted.is_empty() {
            wishes.0.append(&mut wanted);
            redraw.write(RequestRedraw);
        }
        return;
    }
    let keys = &settings.keys;
    if film.is_on() {
        film::show_film(ctx, &pictures, &film, &clock, fleet, keys, &mut wanted);
        if !wanted.is_empty() {
            wishes.0.append(&mut wanted);
            redraw.write(RequestRedraw);
        }
        return;
    }
    show_numbers(ctx, &numbers);
    let hand = tools.bypass_change_detection();
    if tray::show_tray(ctx, &pictures, keys, hand, &mut interface.catalogue, &mut wanted) {
        tools.set_changed();
        redraw.write(RequestRedraw);
    }
    let tools = &*tools;
    let is_grid_visible = terrain.is_grid_visible;
    Strip { pictures: &pictures, tools, fleet, clock: &clock, keys, is_grid_visible, wishes: &mut wanted }
        .show(ctx, interface);
    if interface.is_roster_open {
        let filter = &mut interface.filter;
        if roster::show_roster(ctx, &pictures, fleet, keys, tools.selected_car(), filter, &mut wanted) {
            interface.is_roster_open = false;
        }
    }
    if interface.is_list_of_categories_open
        && categories::show_categories(ctx, &pictures, fleet, interface, &mut wanted)
    {
        interface.is_list_of_categories_open = false;
    }
    if interface.graph.is_open && interface.graph.show(ctx, &pictures, fleet, &mut wanted) {
        interface.graph.is_open = false;
    }
    if interface.timetables.is_open {
        interface.timetables.show(ctx, &pictures, fleet, tools.collects_calls_for(), &mut wanted);
    }
    if interface.is_list_of_stations_open {
        let marked = if let Selection::Station(id) = tools.selection() { Some(id) } else { None };
        if stations::show_stations(ctx, &pictures, fleet, marked, &mut wanted) {
            interface.is_list_of_stations_open = false;
        }
    }
    if let Some(id) = interface.diagram {
        let station = fleet.control().station(id);
        if station.is_none_or(|station| stations::show_large_diagram(ctx, &pictures, fleet, station, &mut wanted)) {
            interface.diagram = None;
        }
    } else {
        ctx.data_mut(|data| data.remove::<i32>(Id::new("DiagramOf")));
    }
    interface.is_popup_shown = false;
    Info { pictures: &pictures, tools, fleet, keys, wishes: &mut wanted }.show(ctx, interface);
    if !matches!(interface.popup, Some(Popup::Menu(_))) && !interface.is_popup_shown {
        interface.popup = None;
    }
    if interface.is_popup_new {
        // What a click opens is only there from the next frame on.
        redraw.write(RequestRedraw);
        interface.is_popup_new = !matches!(interface.popup, None | Some(Popup::Menu(_)));
    }
    if tools.selection() == Selection::Nothing {
        interface.shown = None;
    }
    if let Some(saves) = &mut interface.saves {
        let mut files = Vec::new();
        if saves.show(ctx, &pictures, &mut files) {
            interface.saves = None;
        }
        wanted.extend(files.into_iter().map(Wish::File));
    }
    show_hint(ctx, &hint);
    if !wanted.is_empty() {
        wishes.0.append(&mut wanted);
        redraw.write(RequestRedraw);
    }
}

/// Whether a button for the load of these vehicles loads them or empties them, and what is on it.
fn loading_caption(cars: &[Car]) -> (bool, &'static str) {
    let is_any_empty = cars.iter().any(|car| car.vehicle.load.is_some() && !car.is_loaded);
    (is_any_empty, if is_any_empty { "Naložit vše" } else { "Vyložit vše" })
}

/// Numbers the points a train goes to, on the map and so under all windows.
fn show_numbers(ctx: &Context, numbers: &Numbers) {
    let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::new("Numbers")));
    for (number, place) in &numbers.0 {
        let text = painter.layout_no_wrap(number.to_string(), text_font(), IVORY);
        let size = text.size().ceil() + vec2(10.0, 4.0);
        // Above the place, so that the track can be seen.
        let rect = Rect::from_center_size(egui::pos2(place.x, place.y - 22.0).round(), size);
        painter.add(Face::raised(PLATE).shape(rect));
        painter.galley(rect.min + vec2(5.0, 2.0), text, IVORY);
    }
}

/// Says beside the cursor what a click would do.
fn show_hint(ctx: &Context, hint: &Hint) {
    const MARGIN: egui::Vec2 = vec2(6.0, 6.0);
    if hint.text.is_empty() {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("Hint")));
    let text = painter.layout_no_wrap(hint.text.clone(), text_font(), IVORY);
    let size = text.size().ceil() + 2.0 * MARGIN;
    let mouse = egui::pos2(hint.mouse.x, hint.mouse.y);
    let mut place = mouse + vec2(20.0, 18.0);
    // On the other side of the cursor where it would leave the screen.
    if place.x + size.x > ctx.content_rect().max.x {
        place.x = mouse.x - size.x - 12.0;
    }
    let place = place.round();
    painter.add(Face::raised(PLATE).shape(Rect::from_min_size(place, size)));
    painter.galley(place + MARGIN, text, IVORY);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_give_way_to_another_tool() {
        let mut interface = Interface::default();
        interface.announce("Uloženo".into(), TrackMode::Off);
        assert!(interface.news(TrackMode::Off).is_some());
        assert!(interface.news(TrackMode::Lay).is_none());
        assert!(interface.news(TrackMode::Off).is_none());
    }

    #[test]
    fn the_earliest_alarm_counts() {
        let alarm = Alarm::default();
        alarm.set(Duration::from_secs(5));
        alarm.set(Duration::MAX);
        alarm.set(Duration::from_secs(1));
        alarm.set(Duration::from_secs(9));
        let left = alarm.0.lock().unwrap().unwrap() - Instant::now();
        assert!(left <= Duration::from_secs(1));
    }
}
