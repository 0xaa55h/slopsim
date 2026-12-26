//! The window with the categories of trains, in the order in which they go first.

use super::Interface;
use super::pictures::Pictures;
use super::theme::{MUTED, small_font};
use super::widgets::{Button, ROW_HEIGHT, Written, choice_width, column, entry, note, row, well, write};
use super::window::Window;
use crate::tools::Wish;
use bevy_egui::egui::{Align2, Context, Id, Ui, vec2};
use sim::trains::{Categories, Category, Fleet, LONGEST_CATEGORY_NAME, Role, Train};

const NAME_WIDTH: f32 = 190.0;
const NUMBER_WIDTH: f32 = 22.0;

/// Returns whether the window is to be closed.
pub fn show_categories(
    ctx: &Context,
    pictures: &Pictures,
    fleet: &Fleet,
    interface: &mut Interface,
    wishes: &mut Vec<Wish>,
) -> bool {
    let window = Window { name: "Categories", title: "Priority vlaků", is_on_right: false };
    window.show(ctx, pictures, |ui| {
        let categories = fleet.categories();
        note(ui, "Kdo je výš, má přednost. Ve stejné kategorii jede dřív rychlejší vlak.");
        well(ui, |ui| {
            column(ui, 2.0, |ui| {
                for (i, category) in categories.all().iter().enumerate() {
                    show_category(ui, pictures, categories, (i, category), &mut interface.category, wishes);
                }
            });
        });
        row(ui, 2.0, ROW_HEIGHT, |ui| {
            let name = &mut interface.new_category;
            let written = entry(ui, "NewCategory", name, "Nová kategorie", LONGEST_CATEGORY_NAME, NAME_WIDTH);
            let button = Button::text("AddCategory", "Přidat").enabled(!name.trim().is_empty());
            let is_clicked = button.show(ui).clicked();
            if (is_clicked || matches!(written, Written::Submitted)) && !name.trim().is_empty() {
                wishes.push(Wish::AddCategory(std::mem::take(name)));
            }
        });
    })
}

fn show_category(
    ui: &mut Ui,
    pictures: &Pictures,
    categories: &Categories,
    (i, category): (usize, &Category),
    written: &mut Option<(i32, String)>,
    wishes: &mut Vec<Wish>,
) {
    row(ui, 2.0, ROW_HEIGHT, |ui| {
        let (_, number) = ui.allocate_space(vec2(NUMBER_WIDTH, ROW_HEIGHT));
        write(ui, number, Align2::LEFT_CENTER, &format!("{}.", i + 1), small_font(), MUTED);

        // While the player writes, the old name must not come back.
        let id = category.id;
        let field = format!("Category{id}");
        let is_written = ui.memory(|memory| memory.has_focus(Id::new(&field)));
        let mut name = match written {
            Some((of, name)) if *of == id && is_written => name.clone(),
            _ => category.name.clone(),
        };
        let outcome = entry(ui, &field, &mut name, "", LONGEST_CATEGORY_NAME, NAME_WIDTH);
        if !matches!(outcome, Written::Not) {
            // If something else took the focus before this was drawn, what was written is only remembered.
            let remembered = written.take_if(|(of, _)| *of == id).map(|(_, name)| name);
            let name = if is_written { Some(name) } else { remembered };
            if let Some(name) = name.filter(|name| *name != category.name) {
                wishes.push(Wish::RenameCategory(id, name));
            }
        } else if ui.memory(|memory| memory.has_focus(Id::new(&field))) {
            *written = Some((id, name));
        }

        let is_last = i + 1 == categories.all().len();
        let names = ["CategoryUp", "CategoryDown", "RemoveCategory"].map(|name| format!("{name}{id}"));
        let icon = |i: usize, icon: &str, tooltip| {
            Button::icon(&names[i], pictures.icon(icon), ROW_HEIGHT, tooltip).icon_size(12.0)
        };
        if icon(0, "up", "Větší přednost").enabled(i > 0).show(ui).clicked() {
            wishes.push(Wish::ShiftCategory(id, true));
        }
        if icon(1, "down", "Menší přednost").enabled(!is_last).show(ui).clicked() {
            wishes.push(Wish::ShiftCategory(id, false));
        }
        let (can_remove, tooltip) = match category.role {
            None => (true, "Odebrat. Její vlaky se zase zařadí podle vozů"),
            Some(Role::Shunting) => (false, "Sem patří každý vlak, dokud posunuje"),
            Some(_) => (false, "Sem patří vlaky bez vybrané kategorie"),
        };
        if icon(2, "remove", tooltip).enabled(can_remove).show(ui).clicked() {
            wishes.push(Wish::RemoveCategory(id));
        }
    });
}

/// The category of a train, and all it can be given once that is clicked.
pub fn choose_category(
    ui: &mut Ui,
    fleet: &Fleet,
    train: &Train,
    width: f32,
    is_open: &mut bool,
    wishes: &mut Vec<Wish>,
) {
    let categories = fleet.categories();
    let name = categories.get(fleet.category_of(train)).map_or("", |category| &category.name);
    let origin = if train.category().is_none() { " (podle vozů)" } else { "" };
    let caption = format!("Kategorie: {name}{origin}");
    let tooltip = "Určuje, kdo má přednost. Pořadí změníš ve Správci vozů, tlačítkem Priority";
    if Button::text("ChooseCategory", &caption).tooltip(tooltip).pressed(*is_open).show(ui).clicked() {
        *is_open = !*is_open;
    }
    if !*is_open {
        return;
    }
    let given = categories.all().iter().filter(|category| category.role != Some(Role::Shunting));
    let all: Vec<(Option<i32>, &str)> =
        [(None, "Podle vozů")].into_iter().chain(given.map(|c| (Some(c.id), c.name.as_str()))).collect();
    // As many in each line as there is room for.
    let mut rest = &all[..];
    column(ui, 1.0, |ui| {
        while !rest.is_empty() {
            let fits = |count: &usize| {
                let captions: Vec<&str> = rest[..*count].iter().map(|(_, name)| *name).collect();
                choice_width(ui, &captions) <= width
            };
            let count = (1..=rest.len()).rev().find(fits).unwrap_or(1);
            let (line, further) = rest.split_at(count);
            row(ui, 1.0, ROW_HEIGHT, |ui| {
                for (id, name) in line {
                    let key = format!("Give{}", id.unwrap_or(0));
                    if Button::text(&key, name).pressed(train.category() == *id).show(ui).clicked() {
                        wishes.push(Wish::GiveCategory(*id));
                        *is_open = false;
                    }
                }
            });
            rest = further;
        }
    });
}
