//! The main menu, which covers the whole screen. The game starts with it, before a railway that runs by
//! itself; while a game is being played it stands still behind it.

use super::pictures::Pictures;
use super::saves::SavesWindow;
use super::theme::{Face, INK, IVORY, MUTED, PLATE, WAITING, WINE, bold_font, headline_font, small_font, text_font};
use super::widgets::{Button, ROW_HEIGHT, Style, column, entry, paragraph, row, title, well, write};
use crate::keys::{Action, Keys};
use crate::saves::FileWish;
use crate::scenarios::{SCENARIOS, SOURCE};
use crate::settings::{Settings, Shadows};
use crate::tools::Wish;
use bevy_egui::egui::{Align2, Area, Context, Id, Margin, Order, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use sim::map::Map;
use sim::tracks::Catenary;
use std::time::{SystemTime, UNIX_EPOCH};

const HOME_WIDTH: f32 = 260.0;
const PAGE_WIDTH: f32 = 440.0;
const LINE_HEIGHT: f32 = 36.0;
const TITLE_HEIGHT: f32 = 26.0;
const GAP: f32 = 6.0;
const CAPTION_WIDTH: f32 = 100.0;
/// Digits of the largest seed.
const LONGEST_SEED: usize = 9;

const SIZES: [(&str, i32); 3] = [("4 × 4 km", 1024), ("6 × 6 km", 1536), ("8 × 8 km", 2048)];
const WIRES: [(&str, Catenary); 3] =
    [("25 kV ~", Catenary::Ac25kV), ("3 kV =", Catenary::Dc3kV), ("Bez trolejí", Catenary::None)];

const VOLUMES: [(&str, u32); 5] = [("Vypnuto", 0), ("25 %", 25), ("50 %", 50), ("75 %", 75), ("100 %", 100)];
const SCREENS: [(&str, bool); 2] = [("Okno", false), ("Celá obrazovka", true)];
const EDGES: [(&str, bool); 2] = [("Hrubé", false), ("Vyhlazené", true)];
const SHADOWS: [(&str, Shadows); 3] = [("Žádné", Shadows::None), ("Běžné", Shadows::Usual), ("Jemné", Shadows::Fine)];
const JOLTS: [(&str, u32); 4] = [("Žádné", 0), ("Slabší", 50), ("Běžné", 100), ("Silnější", 200)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuWish {
    Open,
    /// Goes back to the game behind it.
    Close,
    Begin {
        map: Map,
        catenary: Catenary,
    },
    /// By its place in the list.
    BeginScenario(usize),
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    New,
    Load,
    Scenarios,
    Settings,
    Keys,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Hlavní menu",
            Self::New => "Nová hra",
            Self::Load => "Načíst hru",
            Self::Scenarios => "Scénáře",
            Self::Settings => "Nastavení",
            Self::Keys => "Klávesy",
        }
    }
}

#[derive(Debug)]
pub struct Menu {
    page: Page,
    /// How fast the time passed in the game that waits behind it. None if there is no such game.
    pub speed_before: Option<u32>,
    seed: String,
    size: usize,
    wire: usize,
    /// What the next key is to be for.
    awaited: Option<Action>,
}

impl Menu {
    pub fn new(speed_before: Option<u32>) -> Self {
        Self { page: Page::Home, speed_before, seed: any_seed(), size: 0, wire: 0, awaited: None }
    }

    /// Leaves a page, or tells that this is the first one.
    pub fn go_back(&mut self) -> bool {
        if self.awaited.take().is_some() {
            return true;
        }
        let before = if self.page == Page::Keys { Page::Settings } else { Page::Home };
        std::mem::replace(&mut self.page, before) != Page::Home
    }

    /// What the player wants to press a key for, if there is something. It is only told once.
    pub fn take_awaited(&mut self) -> Option<Action> {
        self.awaited.take()
    }

    pub(super) fn show(
        &mut self,
        ctx: &Context,
        pictures: &Pictures,
        settings: &mut Settings,
        saves: &mut Option<SavesWindow>,
        wishes: &mut Vec<Wish>,
    ) {
        let screen = ctx.content_rect();
        let behind = Area::new(Id::new("Menu")).order(Order::Middle).fade_in(false).fixed_pos(screen.min);
        behind.show(ctx, |ui| {
            let (_, rect) = ui.allocate_space(screen.size());
            ui.interact(rect, Id::new("BehindMenu"), Sense::CLICK);
            ui.painter().rect_filled(rect, 0.0, INK.gamma_multiply(0.45));
        });
        let area = Area::new(Id::new(("MenuPage", self.page as u8))).order(Order::Foreground).fade_in(false);
        area.pivot(Align2::CENTER_CENTER).fixed_pos(screen.center()).show(ctx, |ui| {
            let width = if self.page == Page::Home { HOME_WIDTH } else { PAGE_WIDTH };
            column(ui, 0.0, |ui| {
                if self.page == Page::Home {
                    show_name(ui, width);
                }
                show_title(ui, self.page.title(), width);
                super::widgets::framed(ui, Face::raised(PLATE), Margin::same(8), |ui| {
                    column(ui, GAP, |ui| {
                        ui.set_width(width - 16.0);
                        match self.page {
                            Page::Home => self.show_home(ui, wishes),
                            Page::New => self.show_new(ui, wishes),
                            Page::Load => show_saved(ui, saves, wishes),
                            Page::Scenarios => show_scenarios(ui, pictures, wishes),
                            Page::Settings => self.show_settings(ui, settings),
                            Page::Keys => self.show_keys(ui, &mut settings.keys),
                        }
                        if self.page != Page::Home {
                            self.show_end(ui);
                        }
                    });
                });
            });
        });
    }

    fn show_home(&mut self, ui: &mut Ui, wishes: &mut Vec<Wish>) {
        if self.speed_before.is_some() {
            if line(ui, "MenuContinue", "Pokračovat ve hře") {
                wishes.push(Wish::Menu(MenuWish::Close));
            }
            if line(ui, "MenuSave", "Uložit hru") {
                wishes.extend([Wish::Menu(MenuWish::Close), Wish::File(FileWish::ToggleWindow)]);
            }
        }
        for (name, page) in [
            ("MenuNew", Page::New),
            ("MenuLoad", Page::Load),
            ("MenuScenarios", Page::Scenarios),
            ("MenuSettings", Page::Settings),
        ] {
            if line(ui, name, page.title()) {
                self.page = page;
                if page == Page::Load {
                    wishes.push(Wish::File(FileWish::List));
                }
            }
        }
        if line(ui, "MenuQuit", "Ukončit") {
            wishes.push(Wish::Menu(MenuWish::Quit));
        }
    }

    fn show_new(&mut self, ui: &mut Ui, wishes: &mut Vec<Wish>) {
        let width = ui.available_width();
        let about = "Prázdná krajina a dvoukolejná trať z jednoho tunelu do druhého.";
        paragraph(ui, about, text_font(), IVORY, width);
        row(ui, GAP, ROW_HEIGHT, |ui| {
            title(ui, "Číslo mapy", CAPTION_WIDTH);
            entry(ui, "MapSeed", &mut self.seed, "1", LONGEST_SEED, 110.0);
            self.seed.retain(|letter| letter.is_ascii_digit());
            let help = "Podle čísla se rozmístí tunely a lesy. Stejné číslo dá vždy stejnou mapu";
            if Button::text("AnySeed", "Jiné").tooltip(help).show(ui).clicked() {
                self.seed = any_seed();
            }
        });
        row(ui, GAP, ROW_HEIGHT, |ui| {
            title(ui, "Velikost", CAPTION_WIDTH);
            let captions = SIZES.map(|(caption, _)| caption);
            self.size = super::widgets::choice(ui, "MapSize", &captions, Some(self.size), &[]).unwrap_or(self.size);
        });
        row(ui, GAP, ROW_HEIGHT, |ui| {
            title(ui, "Troleje", CAPTION_WIDTH);
            let captions = WIRES.map(|(caption, _)| caption);
            self.wire = super::widgets::choice(ui, "MapWire", &captions, Some(self.wire), &[]).unwrap_or(self.wire);
        });
        if line(ui, "BeginGame", "Začít hru") {
            let map = Map { tiles: SIZES[self.size].1, ..Map::of(self.seed.parse().unwrap_or(1)) };
            wishes.push(Wish::Menu(MenuWish::Begin { map, catenary: WIRES[self.wire].1 }));
        }
    }

    /// What leaving the game would cost, and the way back.
    fn show_end(&mut self, ui: &mut Ui) {
        if self.speed_before.is_some() && !matches!(self.page, Page::Settings | Page::Keys) {
            let warning = "Rozehraná hra se zahodí, pokud není uložená.";
            paragraph(ui, warning, small_font(), WAITING, ui.available_width());
        }
        if Button::text("MenuBack", "Zpět").tooltip("Zpět (Esc)").show(ui).clicked() {
            self.awaited = None;
            self.go_back();
        }
    }

    fn show_settings(&mut self, ui: &mut Ui, settings: &mut Settings) {
        choose(ui, "Volume", "Hlasitost", &VOLUMES, &mut settings.volume);
        choose(ui, "Screen", "Obraz", &SCREENS, &mut settings.is_fullscreen);
        choose(ui, "Smooth", "Hrany", &EDGES, &mut settings.is_smooth);
        choose(ui, "Shadows", "Stíny ve filmu", &SHADOWS, &mut settings.shadows);
        choose(ui, "Jolt", "Cuknutí ve filmu", &JOLTS, &mut settings.jolt);
        let about =
            "Vyhlazené hrany a jemné stíny zatěžují grafickou kartu. Vlak při zastavení cukne jen ve filmovém pohledu.";
        paragraph(ui, about, small_font(), MUTED, ui.available_width());
        if line(ui, "SettingsKeys", "Klávesy") {
            self.page = Page::Keys;
        }
    }

    /// In two columns.
    fn show_keys(&mut self, ui: &mut Ui, keys: &mut Keys) {
        const CAPTION: f32 = 160.0;
        const KEY: f32 = 36.0;
        let actions: Vec<_> = Action::all().collect();
        let rows = actions.len().div_ceil(2);
        column(ui, 1.0, |ui| {
            for i in 0..rows {
                row(ui, 0.0, ROW_HEIGHT, |ui| {
                    for action in [i, i + rows].into_iter().filter_map(|i| actions.get(i)) {
                        title(ui, action.name(), CAPTION);
                        let is_awaited = self.awaited == Some(*action);
                        let letter = if is_awaited { "?".into() } else { keys.letter(*action).to_string() };
                        let name = format!("Key{action:?}");
                        let (_, rect) = ui.allocate_space(vec2(KEY, ROW_HEIGHT));
                        if Button::text(&name, &letter).pressed(is_awaited).show_at(ui, rect).clicked() {
                            self.awaited = if is_awaited { None } else { Some(*action) };
                        }
                        ui.add_space(16.0);
                    }
                });
            }
        });
        let help = if self.awaited.is_some() {
            "Stiskni písmeno. Esc nechá to dosavadní."
        } else {
            "Klepni na písmeno a stiskni jiné. Co ho mělo dosud, dostane to původní."
        };
        paragraph(ui, help, small_font(), MUTED, ui.available_width());
        if Button::text("UsualKeys", "Obnovit výchozí").enabled(*keys != Keys::default()).show(ui).clicked() {
            (*keys, self.awaited) = (Keys::default(), None);
        }
    }
}

/// Lets the player choose one of these.
fn choose<T: Copy + PartialEq>(ui: &mut Ui, name: &str, caption: &str, values: &[(&str, T)], chosen: &mut T) {
    row(ui, GAP, ROW_HEIGHT, |ui| {
        title(ui, caption, CAPTION_WIDTH);
        let captions: Vec<_> = values.iter().map(|(caption, _)| *caption).collect();
        let current = values.iter().position(|(_, value)| value == chosen);
        if let Some(i) = super::widgets::choice(ui, name, &captions, current, &[]) {
            *chosen = values[i].1;
        }
    });
}

/// The name of the game, above the first page.
fn show_name(ui: &mut Ui, width: f32) {
    const HEIGHT: f32 = 76.0;
    let (_, rect) = ui.allocate_space(vec2(width, HEIGHT));
    write(ui, rect.translate(vec2(0.0, -8.0)), Align2::CENTER_CENTER, "Slopsim", headline_font(), IVORY);
}

fn show_title(ui: &mut Ui, text: &str, width: f32) {
    let (_, rect) = ui.allocate_space(vec2(width, TITLE_HEIGHT));
    ui.painter().add(Face::raised(WINE).shape(rect));
    write(ui, rect, Align2::CENTER_CENTER, text, bold_font(), IVORY);
}

/// A button as wide as there is room. Returns whether it is clicked.
fn line(ui: &mut Ui, name: &str, text: &str) -> bool {
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), LINE_HEIGHT));
    Button::text(name, text).show_at(ui, rect).clicked()
}

fn show_saved(ui: &mut Ui, saves: &mut Option<SavesWindow>, wishes: &mut Vec<Wish>) {
    let mut files = Vec::new();
    if let Some(saves) = saves {
        saves.show_list(ui, ui.available_width(), &mut files);
    }
    wishes.extend(files.into_iter().map(Wish::File));
}

fn show_scenarios(ui: &mut Ui, pictures: &Pictures, wishes: &mut Vec<Wish>) {
    const HEIGHT: f32 = 270.0;
    const TEXT: f32 = 340.0;
    well(ui, |ui| {
        ScrollArea::vertical().id_salt("Scenarios").max_height(HEIGHT).show(ui, |ui| {
            for (i, scenario) in SCENARIOS.iter().enumerate() {
                let about = ui.painter().layout(scenario.about.into(), small_font(), MUTED, TEXT);
                let size = vec2(ui.available_width(), about.size().y.ceil() + 34.0);
                let (_, rect) = ui.allocate_space(size);
                let name = format!("Scenario{i}");
                if Button::text(&name, "").style(Style::Row).show_at(ui, rect).clicked() {
                    wishes.push(Wish::Menu(MenuWish::BeginScenario(i)));
                }
                let inside = rect.shrink2(vec2(8.0, 6.0));
                let text = ui.new_child(UiBuilder::new().max_rect(inside));
                let head = Rect::from_min_size(inside.min, vec2(inside.width(), 18.0));
                write(&text, head, Align2::LEFT_CENTER, scenario.name, bold_font(), IVORY);
                text.painter().galley(pos2(inside.min.x, inside.min.y + 21.0), about, MUTED);
                let mark = Rect::from_center_size(pos2(rect.max.x - 20.0, rect.center().y), vec2(20.0, 20.0));
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                text.painter().image(pictures.icon("play"), mark, whole, IVORY);
            }
        });
    });
    paragraph(ui, SOURCE, small_font(), MUTED, ui.available_width());
}

/// Another one each time.
fn any_seed() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (now.as_micros() % 1_000_000).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_back_ends_at_the_first_page() {
        let mut menu = Menu::new(None);
        menu.page = Page::Scenarios;
        assert!(menu.go_back());
        assert!(!menu.go_back() && menu.page == Page::Home);
        menu.page = Page::Keys;
        menu.awaited = Some(Action::Film);
        assert!(menu.go_back() && menu.page == Page::Keys, "only the key is given up");
        assert!(menu.go_back() && menu.page == Page::Settings);
    }

    #[test]
    fn every_seed_can_be_used() {
        assert!("9".repeat(LONGEST_SEED).parse::<i32>().is_ok() && any_seed().parse::<i32>().is_ok());
        assert!(SIZES.iter().all(|(_, tiles)| *tiles <= Map::MOST_TILES));
    }
}
