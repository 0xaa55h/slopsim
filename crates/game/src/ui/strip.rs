//! The strip along the top of the screen: menus with the tools and all windows, a line that says what goes on, and
//! the time.

use super::pictures::Pictures;
use super::theme::{Face, IVORY, PLATE, SUNKEN, bold_font, small_font, text_font};
use super::widgets::{Button, Style, column, cut_text, explain, framed, list_row, width_of, write};
use super::window::STRIP_HEIGHT;
use super::{Interface, Popup};
use crate::clock::{Clock, TIME_SPEEDS};
use crate::keys::{Action, Keys};
use crate::saves::FileWish;
use crate::tools::mode::{Group, LAND, REMOVING, TRACKS, TRAFFIC, TRAINS};
use crate::tools::{Selection, Tools, Wish};
use crate::ui::MenuWish;
use bevy_egui::egui::{Align2, Area, Context, Id, Margin, Order, Rect, Sense, Ui, pos2, vec2};
use sim::trains::Fleet;
use std::time::Duration;

const MARGIN: f32 = 2.0;
const ICON: f32 = 16.0;
const TIME_WIDTH: f32 = 50.0;
/// A narrower strip has no icons beside the names of the menus, so that there is room for the news.
const WIDTH_WITH_ICONS: f32 = 1000.0;
const ITEM_HEIGHT: f32 = 26.0;
/// How long news stay in the strip.
pub const ANNOUNCED_FOR: Duration = Duration::from_secs(5);

struct Menu {
    /// That of its button.
    name: &'static str,
    icon: &'static str,
    caption: &'static str,
    tools: Option<&'static Group>,
}

const fn menu(name: &'static str, icon: &'static str, caption: &'static str, tools: Option<&'static Group>) -> Menu {
    Menu { name, icon, caption, tools }
}

static MENUS: [Menu; 7] = [
    menu("MenuGame", "menu", "Hra", None),
    menu("MenuEdit", "undo", "Úpravy", Some(&REMOVING)),
    menu("MenuTracks", "lay", "Koleje", Some(&TRACKS)),
    menu("MenuTraffic", "signal", "Doprava", Some(&TRAFFIC)),
    menu("MenuTrains", "train", "Vlaky", Some(&TRAINS)),
    menu("MenuLand", "scenery", "Krajina", Some(&LAND)),
    menu("MenuView", "look", "Zobrazit", None),
];

/// Something in a menu.
struct Item {
    name: String,
    icon: &'static str,
    caption: &'static str,
    /// What does the same on the keyboard.
    key: String,
    is_chosen: bool,
    is_enabled: bool,
    wish: Wish,
}

impl Item {
    fn new(name: impl Into<String>, icon: &'static str, caption: &'static str, key: String, wish: Wish) -> Self {
        Self { name: name.into(), icon, caption, key, is_chosen: false, is_enabled: true, wish }
    }

    fn chosen(self, is_chosen: bool) -> Self {
        Self { is_chosen, ..self }
    }
}

pub struct Strip<'a> {
    pub pictures: &'a Pictures,
    pub tools: &'a Tools,
    pub fleet: &'a Fleet,
    pub clock: &'a Clock,
    pub keys: &'a Keys,
    pub is_grid_visible: bool,
    pub wishes: &'a mut Vec<Wish>,
}

impl Strip<'_> {
    pub fn show(mut self, ctx: &Context, interface: &mut Interface) {
        let screen = ctx.content_rect();
        let area = Area::new(Id::new("Strip")).order(Order::Middle).fade_in(false).fixed_pos(screen.min);
        area.show(ctx, |ui| {
            let (_, rect) = ui.allocate_space(vec2(screen.width(), STRIP_HEIGHT));
            ui.painter().add(Face::raised(PLATE).shape(rect));
            self.fill(ui, rect.shrink(MARGIN), interface);
        });
    }

    fn fill(&mut self, ui: &mut Ui, rect: Rect, interface: &mut Interface) {
        const GAP: f32 = 1.0;
        let has_icons = ui.ctx().content_rect().width() >= WIDTH_WITH_ICONS;
        let mut left = rect.min;
        let mut open = None;
        for (i, menu) in MENUS.iter().enumerate() {
            let button = Button::text(menu.name, menu.caption).style(Style::Row);
            let button = if has_icons { button.with_icon(self.pictures.icon(menu.icon), ICON) } else { button };
            let place = Rect::from_min_size(left, vec2(button.width(ui), rect.height()));
            let heading = button.pressed(interface.popup == Some(Popup::Menu(i))).show_at(ui, place);
            if heading.clicked() {
                interface.toggle_popup(Popup::Menu(i));
            } else if heading.hovered() && matches!(interface.popup, Some(Popup::Menu(other)) if other != i) {
                // Once one is open, the mouse only has to move to another.
                interface.popup = Some(Popup::Menu(i));
            }
            if interface.popup == Some(Popup::Menu(i)) {
                open = Some((menu, place));
            }
            left.x += place.width() + GAP;
        }
        let headings = Rect::from_min_max(rect.min, pos2(left.x, rect.max.y));
        if let Some((menu, place)) = open {
            self.drop_down(ui.ctx(), menu, place, headings, interface);
        }

        let mut right = rect.max.x;
        let small = vec2(rect.height() + 4.0, rect.height());
        for i in (0..TIME_SPEEDS.len()).rev() {
            let place = Rect::from_min_size(pos2(right - small.x, rect.min.y), small);
            time_button(ui, self.pictures, self.clock, i, "", place, self.wishes);
            right -= small.x + GAP;
        }
        right -= 3.0;
        let time = self.fleet.time();
        let place = Rect::from_min_max(pos2(right - TIME_WIDTH, rect.min.y), pos2(right, rect.max.y));
        ui.painter().add(Face::sunken(SUNKEN).shape(place));
        write(ui, place, Align2::CENTER_CENTER, &time.to_string(), bold_font(), IVORY);
        let over = ui.interact(place, Id::new("TimeOfDay"), Sense::HOVER);
        explain(&over, &format!("Čas ve hře, {}. den", time.day()));
        right -= TIME_WIDTH + 4.0;
        self.tell(ui, Rect::from_min_max(pos2(left.x + 4.0, rect.min.y), pos2(right, rect.max.y)), interface);
    }

    /// Says what is new, or what the trains are doing.
    fn tell(&self, ui: &Ui, rect: Rect, interface: &mut Interface) {
        ui.painter().add(Face::sunken(SUNKEN).shape(rect));
        let room = rect.shrink2(vec2(8.0, 2.0));
        let text = match interface.news(self.tools.mode()) {
            Some((news, left)) => {
                ui.ctx().request_repaint_after(left);
                news.to_owned()
            }
            None => sum_up(self.fleet),
        };
        let galley = cut_text(ui, &text, text_font(), IVORY, room.width());
        let place = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), room).min.round();
        ui.painter().galley(place, galley, IVORY);
        if width_of(ui, &text) > room.width() {
            explain(&ui.interact(rect, Id::new("News"), Sense::HOVER), &text);
        }
    }

    fn drop_down(&mut self, ctx: &Context, menu: &Menu, under: Rect, headings: Rect, interface: &mut Interface) {
        const EDGE: i8 = 3;
        let items = self.items(menu, interface);
        let area = Area::new(Id::new(("DropDown", menu.name))).order(Order::Foreground).fade_in(false);
        let shown = area.fixed_pos(under.left_bottom()).constrain_to(ctx.content_rect()).show(ctx, |ui| {
            let key_width = |item: &Item| ui.painter().layout_no_wrap(item.key.clone(), small_font(), IVORY).size().x;
            let captions = items.iter().map(|item| width_of(ui, item.caption)).fold(0.0, f32::max);
            let keys = items.iter().map(key_width).fold(0.0, f32::max);
            // The edges, an icon, and a gap before the key.
            let width = (captions + keys + 16.0 + ICON + 8.0 + 28.0).ceil();
            framed(ui, Face::raised(PLATE), Margin::same(EDGE), |ui| {
                column(ui, 1.0, |ui| {
                    for item in items {
                        let button = Button::new(&item.name, vec2(width, ITEM_HEIGHT));
                        let button = button.pressed(item.is_chosen).enabled(item.is_enabled);
                        let icon = self.pictures.icon(item.icon);
                        if list_row(ui, button, Some(icon), item.caption, &item.key).clicked() {
                            self.wishes.push(item.wish);
                            interface.popup = None;
                        }
                    }
                });
            });
        });
        if is_pressed_outside(ctx, &[headings, shown.response.rect]) {
            interface.popup = None;
        }
    }

    fn items(&self, menu: &Menu, interface: &Interface) -> Vec<Item> {
        let key = |action| self.keys.letter(action).to_string();
        let tools = menu.tools.iter().flat_map(|group| group.tools).map(|tool| {
            let letter = tool.letter(self.keys).map_or_else(String::new, String::from);
            let item = Item::new(format!("Item{:?}", tool.mode), tool.icon, tool.name, letter, Wish::Toggle(tool.mode));
            item.chosen(self.tools.mode() == tool.mode)
        });
        let others = match menu.name {
            "MenuGame" => vec![
                Item::new("ShowMenu", "menu", "Hlavní menu", "Esc".into(), Wish::Menu(MenuWish::Open)),
                Item::new("ShowSaves", "save", "Uložit a načíst", "Ctrl+S".into(), Wish::File(FileWish::ToggleWindow))
                    .chosen(interface.is_saving()),
            ],
            "MenuEdit" => vec![Item::new("Undo", "undo", "Zpět", "Ctrl+Z".into(), Wish::Undo)],
            "MenuTrains" => vec![
                Item::new("ShowRoster", "fleet", "Správce vozů", key(Action::ShowRoster), Wish::ToggleRoster)
                    .chosen(interface.is_roster_open),
                Item::new("OpenTimetables", "timetables", "Jízdní řády", String::new(), Wish::ToggleTimetables)
                    .chosen(interface.timetables.is_open),
                Item::new("OpenGraph", "graph", "Grafikon", String::new(), Wish::ToggleGraph)
                    .chosen(interface.is_graph_open()),
            ],
            "MenuView" => {
                let film = Item::new("OpenFilm", "play", "Filmový pohled", key(Action::Film), Wish::Film);
                vec![
                    Item::new(
                        "ShowStations",
                        "stations",
                        "Správce stanic",
                        key(Action::ShowStations),
                        Wish::ToggleStations,
                    )
                    .chosen(interface.is_list_of_stations_open),
                    Item::new("Tunnel", "tunnel", "Další tunel", key(Action::ShowNextTunnel), Wish::ShowNextTunnel),
                    Item::new("ShowGrid", "grid", "Mřížka", key(Action::ShowGrid), Wish::ToggleGrid)
                        .chosen(self.is_grid_visible),
                    Item { is_enabled: matches!(self.tools.selection(), Selection::Train(..)), ..film },
                ]
            }
            _ => Vec::new(),
        };
        // What is used most comes first.
        if menu.name == "MenuEdit" { others.into_iter().chain(tools).collect() } else { tools.chain(others).collect() }
    }
}

/// Whether the mouse has just been pressed somewhere else than in these places.
pub fn is_pressed_outside(ctx: &Context, places: &[Rect]) -> bool {
    ctx.input(|input| {
        let mouse = input.pointer.interact_pos();
        input.pointer.any_pressed() && mouse.is_some_and(|at| !places.iter().any(|place| place.contains(at)))
    })
}

/// Those that are only here, for a test that they all exist.
#[cfg(test)]
pub fn icons() -> impl Iterator<Item = &'static str> {
    MENUS.iter().map(|menu| menu.icon).chain(["save", "fleet", "timetables", "graph", "stations", "tunnel", "grid"])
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

/// How many trains there are and what they do.
fn sum_up(fleet: &Fleet) -> String {
    if fleet.trains().is_empty() {
        return "Vyber nástroj v nabídce, nebo klepni na mapu.".into();
    }
    let trains = fleet.trains().values();
    let count = |counts: fn(&sim::trains::Train) -> bool| trains.clone().filter(|train| counts(train)).count();
    let going = count(|train| train.speed() > 0.0);
    let waiting = count(|train| train.speed() <= 0.0 && train.trip().is_some());
    let powered = count(sim::trains::Train::is_powered);
    let parked: usize = trains.filter(|train| !train.is_powered()).map(|train| train.cars().len()).sum();
    format!("Vlaky: {powered}, jede {going}, čeká {waiting}. Odstavené vozy: {parked}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::mode::GROUPS;

    #[test]
    fn every_group_of_tools_has_a_menu() {
        for group in GROUPS {
            let first = group.tools[0].mode;
            let menus = MENUS.iter().filter_map(|menu| menu.tools).filter(|tools| tools.tools[0].mode == first);
            assert_eq!(menus.count(), 1, "{first:?}");
        }
    }
}
