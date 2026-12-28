//! A list that opens over everything else, to choose one of many things. It is always whole on the screen, scrolls, and
//! can be searched when it is long.

use super::strip::is_pressed_outside;
use super::theme::{Face, PLATE, SUNKEN};
use super::widgets::{Button, ROW_HEIGHT, Written, column, entry, framed, list_row, note};
use super::window::{GAP, STRIP_HEIGHT};
use bevy_egui::egui::{Align2, Area, Id, Key, Margin, Order, Rect, ScrollArea, Ui, vec2};

const MOST_HEIGHT: f32 = 320.0;
const WIDTH: f32 = 300.0;
const FROM_EDGE: f32 = 8.0;
const MARGIN: f32 = 5.0;
/// Shorter lists need no search.
const SEARCHED_FROM: usize = 9;
const LONGEST_SEARCH: usize = 40;

pub enum Picked {
    Nothing,
    Item(i32),
    /// The player wants none of them.
    Away,
}

pub struct Picker<'a> {
    /// Buttons are named after it and the number of what they stand for.
    pub key: &'static str,
    pub items: &'a [(i32, &'a str)],
    pub chosen: i32,
    /// It has been opened and not been seen yet.
    pub is_new: &'a mut bool,
}

impl Picker<'_> {
    /// Opens at a button, on the side of it where there is more room.
    pub fn show(self, ui: &Ui, button: Rect, search: &mut String) -> Picked {
        let ctx = ui.ctx();
        let screen = ctx.content_rect();
        let below = screen.max.y - button.max.y - FROM_EDGE;
        let above = button.min.y - screen.min.y - STRIP_HEIGHT - FROM_EDGE;
        let has_search = self.items.len() >= SEARCHED_FROM;
        // Its edges, the search and the edges of the list.
        let around = 2.0 * MARGIN + if has_search { ROW_HEIGHT + GAP } else { 0.0 } + 2.0;
        let wanted = (self.items.len() as f32 * ROW_HEIGHT + around).min(MOST_HEIGHT);
        let is_below = wanted <= below || below >= above;
        let height = wanted.min(if is_below { below } else { above }) - around;
        let (pivot, corner) =
            if is_below { (Align2::LEFT_TOP, button.left_bottom()) } else { (Align2::LEFT_BOTTOM, button.left_top()) };
        let area = Area::new(Id::new(("Picker", self.key))).order(Order::Foreground).fade_in(false);
        let area = area.pivot(pivot).fixed_pos(corner).constrain_to(screen);
        let shown = area.show(ctx, |ui| {
            let is_measured = !ui.is_sizing_pass();
            framed(ui, Face::raised(PLATE), Margin::same(MARGIN as i8), |ui| {
                column(ui, GAP, |ui| {
                    let is_submitted = has_search && self.search(ui, search);
                    let found: Vec<_> = self.items.iter().filter(|(_, name)| matches(name, search)).collect();
                    let clicked = self.list(ui, &found, height);
                    // At first it is only measured, and what is asked for then is forgotten.
                    *self.is_new &= !is_measured;
                    match found.first() {
                        Some((first, _)) if is_submitted && !search.trim().is_empty() => Some(*first),
                        _ => clicked,
                    }
                })
            })
        });
        if let Some(id) = shown.inner {
            Picked::Item(id)
        } else if is_pressed_outside(ctx, &[button, shown.response.rect])
            || ctx.input(|input| input.key_pressed(Key::Escape))
        {
            Picked::Away
        } else {
            Picked::Nothing
        }
    }

    /// Tells whether Enter was pressed.
    fn search(&self, ui: &mut Ui, search: &mut String) -> bool {
        let name = format!("Find{}", self.key);
        if *self.is_new {
            ui.memory_mut(|memory| memory.request_focus(Id::new(&name)));
        }
        matches!(entry(ui, &name, search, "Hledat", LONGEST_SEARCH, WIDTH), Written::Submitted)
    }

    fn list(&self, ui: &mut Ui, found: &[&(i32, &str)], height: f32) -> Option<i32> {
        let mut clicked = None;
        framed(ui, Face::sunken(SUNKEN), Margin::same(1), |ui| {
            ui.set_min_size(vec2(WIDTH - 2.0, height));
            ui.set_max_width(WIDTH - 2.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if found.is_empty() {
                note(ui, "  Nic takového tu není.");
                return;
            }
            let mut area = ScrollArea::vertical().id_salt(self.key).auto_shrink(false).max_height(height);
            if *self.is_new {
                let at = found.iter().position(|(id, _)| *id == self.chosen).unwrap_or(0);
                area = area.vertical_scroll_offset((at as f32 * ROW_HEIGHT - height / 2.0).max(0.0));
            }
            area.show_rows(ui, ROW_HEIGHT, found.len(), |ui, rows| {
                for (id, name) in &found[rows] {
                    let key = format!("{}{id}", self.key);
                    let button = Button::new(&key, vec2(ui.available_width(), ROW_HEIGHT));
                    if list_row(ui, button.pressed(*id == self.chosen), None, name, "").clicked() {
                        clicked = Some(*id);
                    }
                }
            });
        });
        clicked
    }
}

/// Whether a name has all the words in it, however they are written.
fn matches(name: &str, search: &str) -> bool {
    let name = plain(name);
    plain(search).split_whitespace().all(|word| name.contains(word))
}

/// Small letters without accents.
fn plain(text: &str) -> String {
    let without_accent = |letter| match letter {
        'á' | 'ä' => 'a',
        'č' => 'c',
        'ď' => 'd',
        'é' | 'ě' => 'e',
        'í' => 'i',
        'ĺ' | 'ľ' => 'l',
        'ň' => 'n',
        'ó' | 'ö' | 'ô' => 'o',
        'ř' | 'ŕ' => 'r',
        'š' => 's',
        'ť' => 't',
        'ú' | 'ů' | 'ü' => 'u',
        'ý' => 'y',
        'ž' => 'z',
        other => other,
    };
    text.chars().flat_map(char::to_lowercase).map(without_accent).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_without_accents() {
        assert!(matches("Os 4823 Jihlava město – Žďár", "mesto"));
        assert!(matches("Os 4823 Jihlava město – Žďár", "ZDAR 48"));
        assert!(matches("Os 4823", "  "));
        assert!(!matches("Os 4823 Jihlava", "Brno"));
    }
}
