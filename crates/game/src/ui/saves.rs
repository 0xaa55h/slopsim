//! Where the player saves the game under a name and goes back to an older one.

use super::pictures::Pictures;
use super::theme::{GOING, IVORY, MUTED, WAITING, small_font, text_font};
use super::widgets::{Button, ROW_HEIGHT, Written, column, cut_text, entry, note, paragraph, row, well, write};
use super::window::Window;
use crate::saves::FileWish;
use bevy_egui::egui::{Align2, Context, Rect, ScrollArea, Ui, vec2};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use sim::saves::{LONGEST_NAME, SavedFile, clean_name};
use std::time::SystemTime;

const LIST_WIDTH: f32 = 380.0;
const LIST_HEIGHT: f32 = 220.0;
/// Of the well around the list.
const EDGES: f32 = 16.0;

/// The window while it is open.
#[derive(Debug, Default)]
pub struct SavesWindow {
    /// What to call the next save.
    pub name: String,
    pub games: Vec<SavedFile>,
    /// How it went, and whether well.
    pub news: Option<(String, bool)>,
    /// The game that a second click deletes.
    doomed: Option<String>,
}

impl SavesWindow {
    pub fn new(games: Vec<SavedFile>, name: String) -> Self {
        Self { games, name, ..Self::default() }
    }

    /// Lists other games.
    pub fn list(&mut self, games: Vec<SavedFile>) {
        (self.games, self.doomed) = (games, None);
    }

    /// Returns whether it is to be closed.
    pub fn show(&mut self, ctx: &Context, pictures: &Pictures, wishes: &mut Vec<FileWish>) -> bool {
        let window = Window { name: "Saves", title: "Uložené hry", is_on_right: false };
        window.show(ctx, pictures, |ui| {
            self.write_name(ui, wishes);
            self.show_list(ui, LIST_WIDTH + EDGES, wishes);
        })
    }

    /// The games there are, and how it went.
    pub(super) fn show_list(&mut self, ui: &mut Ui, width: f32, wishes: &mut Vec<FileWish>) {
        let inside = width - EDGES;
        well(ui, |ui| {
            ui.set_min_size(vec2(inside, LIST_HEIGHT));
            let area = ScrollArea::vertical().id_salt("Saves").auto_shrink(false);
            area.max_height(LIST_HEIGHT).max_width(inside).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                column(ui, 1.0, |ui| self.show_games(ui, wishes));
            });
        });
        let (news, color) = match &self.news {
            Some((news, true)) => (news.as_str(), GOING),
            Some((news, false)) => (news.as_str(), WAITING),
            None => (" ", MUTED),
        };
        paragraph(ui, news, small_font(), color, width);
    }

    fn write_name(&mut self, ui: &mut Ui, wishes: &mut Vec<FileWish>) {
        const GAP: f32 = 4.0;
        let help = "Uloží koleje, nádraží, návěstidla i vlaky na cestě. Hra stejného názvu se přepíše";
        let button = Button::text("SaveGame", "Uložit").tooltip(help);
        let width = LIST_WIDTH + EDGES - button.width(ui) - GAP;
        let is_wanted = row(ui, GAP, ROW_HEIGHT, |ui| {
            let written = entry(ui, "SaveName", &mut self.name, "Název", LONGEST_NAME, width);
            button.show(ui).clicked() || matches!(written, Written::Submitted)
        });
        if is_wanted {
            match clean_name(&self.name) {
                name if name.is_empty() => {
                    self.news = Some(("Napiš, jak se má uložená hra jmenovat".into(), false));
                }
                name => wishes.push(FileWish::Save(name)),
            }
        }
    }

    fn show_games(&mut self, ui: &mut Ui, wishes: &mut Vec<FileWish>) {
        const GAP: f32 = 4.0;
        if self.games.is_empty() {
            note(ui, "Zatím nic uloženého.");
        }
        for (i, game) in self.games.iter().enumerate() {
            let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
            let mut right = rect.max.x;
            let mut place = |width: f32| {
                let place =
                    Rect::from_min_size(bevy_egui::egui::pos2(right - width, rect.min.y), vec2(width, ROW_HEIGHT));
                right -= width + GAP;
                place
            };
            // Gone for good, so it takes two clicks.
            let is_sure = self.doomed.as_ref() == Some(&game.name);
            let name = format!("Delete{i}");
            let delete = Button::text(&name, if is_sure { "Opravdu?" } else { "Smazat" });
            if delete.show_at(ui, place(delete.width(ui).max(66.0))).clicked() {
                if is_sure {
                    wishes.push(FileWish::Delete(game.name.clone()));
                }
                self.doomed = Some(game.name.clone());
            }
            let name = format!("Load{i}");
            let load = Button::text(&name, "Načíst").tooltip("Současná hra se zahodí, pokud není uložená");
            if load.show_at(ui, place(load.width(ui))).clicked() {
                wishes.push(FileWish::Load(game.name.clone()));
            }
            let saved = written_out(game.saved, TimeZone::system());
            let width = ui.painter().layout_no_wrap(saved.clone(), small_font(), MUTED).size().x.ceil();
            write(ui, place(width), Align2::LEFT_CENTER, &saved, small_font(), MUTED);
            let title = cut_text(ui, &game.name, text_font(), IVORY, right - rect.min.x);
            let room = Rect::from_min_max(rect.min, bevy_egui::egui::pos2(right, rect.max.y));
            let at = Align2::LEFT_CENTER.align_size_within_rect(title.size(), room).min.round();
            ui.painter().galley(at, title, IVORY);
        }
    }
}

/// A day and an hour, the Czech way.
fn written_out(time: SystemTime, zone: TimeZone) -> String {
    let Ok(time) = Timestamp::try_from(time) else { return String::new() };
    let time = time.to_zoned_datetime(zone);
    format!("{}. {}. {} {}:{:02}", time.day(), time.month(), time.year(), time.hour(), time.minute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn days_are_written_the_czech_way() {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        assert_eq!(written_out(time, TimeZone::UTC), "14. 11. 2023 22:13");
    }
}
