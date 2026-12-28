//! Small building blocks of the interface. Nothing but lines to write in takes the keyboard, so
//! WASD keeps moving the camera.

use super::pictures::Pictures;
use super::theme::{
    DAYLIGHT, Face, IVORY, MUTED, PLATE, RAISED, SUNKEN, WINE, darkened, lightened, small_font, text_font,
};
use bevy_egui::egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use bevy_egui::egui::{
    Align, Align2, Color32, FontId, Frame, Galley, Id, Layout, Margin, Pos2, Rect, Response, Sense, Shape, TextEdit,
    TextWrapMode, TextureId, Tooltip, Ui, UiBuilder, Vec2, pos2, vec2,
};
use sim::trains::{Car, Vehicle};
use std::sync::Arc;

pub const ROW_HEIGHT: f32 = 24.0;
/// Metres shown by the pictures of vehicles from top to bottom.
pub const PICTURE_HEIGHT: f32 = 5.0;
/// All of a picture.
const WHOLE: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 1.0, y: 1.0 } };

/// How buttons look while nothing happens to them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Plain,
    /// Without edges until pointed at, for rows of a list and vehicles in a train.
    Row,
    Car,
    /// In the title bar of a window.
    Title,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Normal,
    Hovered,
    /// Held down, or chosen.
    Pressed,
    Disabled,
}

impl Style {
    fn draw(self, state: State, rect: Rect) -> Shape {
        let face = match (self, state) {
            (_, State::Pressed) => Face::sunken(IVORY),
            (Self::Car, State::Hovered) => return Shape::rect_filled(rect, 0.0, IVORY.gamma_multiply(0.45)),
            (Self::Row | Self::Car, State::Normal | State::Disabled) => return Shape::Noop,
            (Self::Plain, State::Normal) | (Self::Row, State::Hovered) => Face::raised(RAISED),
            (Self::Plain, State::Hovered) => Face::raised(lightened(RAISED, 0.12)),
            (Self::Plain, State::Disabled) => Face::raised(PLATE),
            (Self::Title, State::Hovered) => Face::raised(lightened(WINE, 0.15)),
            (Self::Title, State::Normal | State::Disabled) => Face::raised(WINE),
        };
        face.shape(rect)
    }
}

/// A button, found by its name.
#[derive(Clone, Copy)]
pub struct Button<'a> {
    name: &'a str,
    style: Style,
    size: Vec2,
    icon: Option<(TextureId, f32)>,
    /// Whether the icon has colours of its own.
    is_coloured: bool,
    text: &'a str,
    tooltip: &'a str,
    is_pressed: bool,
    is_disabled: bool,
}

impl<'a> Button<'a> {
    /// `size` is the least it takes.
    pub fn new(name: &'a str, size: Vec2) -> Self {
        Self {
            name,
            style: Style::Plain,
            size,
            icon: None,
            is_coloured: false,
            text: "",
            tooltip: "",
            is_pressed: false,
            is_disabled: false,
        }
    }

    pub fn text(name: &'a str, text: &'a str) -> Self {
        Self { text, ..Self::new(name, vec2(28.0, ROW_HEIGHT)) }
    }

    /// A picture in a button of this height, explained by a tooltip.
    pub fn icon(name: &'a str, icon: TextureId, size: f32, tooltip: &'a str) -> Self {
        Self { icon: Some((icon, size - 8.0)), tooltip, ..Self::new(name, vec2(size + 4.0, size)) }
    }

    pub fn style(self, style: Style) -> Self {
        Self { style, ..self }
    }

    pub fn beside(self, text: &'a str) -> Self {
        Self { text, ..self }
    }

    /// An icon before the text.
    pub fn with_icon(self, icon: TextureId, size: f32) -> Self {
        Self { icon: Some((icon, size)), ..self }
    }

    pub fn icon_size(self, size: f32) -> Self {
        Self { icon: self.icon.map(|(icon, _)| (icon, size)), ..self }
    }

    pub fn coloured(self) -> Self {
        Self { is_coloured: true, ..self }
    }

    pub fn tooltip(self, tooltip: &'a str) -> Self {
        Self { tooltip, ..self }
    }

    pub fn pressed(self, is_pressed: bool) -> Self {
        Self { is_pressed, ..self }
    }

    pub fn enabled(self, is_enabled: bool) -> Self {
        Self { is_disabled: !is_enabled, ..self }
    }

    pub fn width(self, ui: &Ui) -> f32 {
        const BESIDE_ICON: f32 = 4.0;
        const PADDING: f32 = 8.0;
        let text = if self.text.is_empty() { 0.0 } else { width_of(ui, self.text) };
        let icon = self.icon.map_or(0.0, |(_, size)| size);
        let gap = if text > 0.0 && icon > 0.0 { BESIDE_ICON } else { 0.0 };
        (icon + gap + text + 2.0 * PADDING).ceil().max(self.size.x)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (_, rect) = ui.allocate_space(vec2(self.width(ui), self.size.y));
        self.show_at(ui, rect)
    }

    pub fn show_at(self, ui: &mut Ui, rect: Rect) -> Response {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
        if self.is_disabled {
            inner.disable();
        }
        let response = inner.interact(rect, Id::new(self.name), Sense::CLICK);
        let state = if self.is_disabled {
            State::Disabled
        } else if self.is_pressed || response.is_pointer_button_down_on() {
            State::Pressed
        } else if response.hovered() {
            State::Hovered
        } else {
            State::Normal
        };
        let ink = match state {
            State::Normal | State::Hovered => IVORY,
            State::Pressed => super::theme::INK,
            State::Disabled => super::theme::FADED,
        };
        ui.painter().add(self.style.draw(state, rect));
        let mut room = rect;
        if let Some((icon, size)) = self.icon {
            let middle =
                if self.text.is_empty() { rect.center() } else { rect.left_center() + vec2(8.0 + size / 2.0, 0.0) };
            let corner = (middle - Vec2::splat(size / 2.0)).round();
            let tint = if self.is_coloured { Color32::WHITE } else { ink };
            ui.painter().image(icon, Rect::from_min_size(corner, Vec2::splat(size)), WHOLE, tint);
            room.min.x = corner.x + size - 4.0;
        }
        if !self.text.is_empty() {
            write(ui, room, Align2::CENTER_CENTER, self.text, text_font(), ink);
        }
        explain(&response, self.tooltip);
        response
    }
}

/// A row of a list, as wide and high as the button: its text from the left, after an icon if there is one, and a key
/// at its right end.
pub fn list_row(ui: &mut Ui, button: Button, icon: Option<TextureId>, text: &str, key: &str) -> Response {
    const ICON: f32 = 16.0;
    let (_, rect) = ui.allocate_space(button.size);
    let response = button.style(Style::Row).show_at(ui, rect);
    let ink = if button.is_disabled {
        super::theme::FADED
    } else if button.is_pressed || response.is_pointer_button_down_on() {
        super::theme::INK
    } else {
        IVORY
    };
    let mut room = rect.shrink2(vec2(8.0, 0.0));
    if let Some(icon) = icon {
        let place = Align2::LEFT_CENTER.align_size_within_rect(Vec2::splat(ICON), room);
        ui.painter().image(icon, place, WHOLE, ink);
        room.min.x += ICON + 8.0;
    }
    if !key.is_empty() {
        write(ui, room, Align2::RIGHT_CENTER, key, small_font(), if ink == IVORY { MUTED } else { ink });
    }
    let text = cut_text(ui, text, text_font(), ink, room.width());
    let place = Align2::LEFT_CENTER.align_size_within_rect(text.size(), room).min.round();
    ui.painter().galley(place, text, ink);
    response
}

/// Shows a tooltip while the mouse rests on something.
pub fn explain(response: &Response, tooltip: &str) {
    if tooltip.is_empty() {
        return;
    }
    let shown = if response.enabled() { Tooltip::for_enabled(response) } else { Tooltip::for_disabled(response) };
    shown.gap(4.0).show(|ui| write_tooltip(ui, tooltip));
}

/// The same beside the mouse, for something large with many things in it.
pub fn explain_at_mouse(response: &Response, tooltip: &str) {
    Tooltip::for_enabled(response).at_pointer().gap(14.0).show(|ui| write_tooltip(ui, tooltip));
}

fn write_tooltip(ui: &mut Ui, tooltip: &str) {
    let edges = ui.painter().add(Shape::Noop);
    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
    let text = ui.label(tooltip).rect;
    ui.painter().set(edges, Face::raised(super::theme::INK).edges(text.expand2(vec2(8.0, 5.0))));
}

/// How wide a text is in the usual font.
pub fn width_of(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.into(), text_font(), IVORY).size().x
}

/// Writes a text in a place, on one line however long it is.
pub fn write(ui: &Ui, rect: Rect, align: Align2, text: &str, font: FontId, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let place = align.align_size_within_rect(galley.size(), rect).min.round();
    ui.painter().galley(place, galley, color);
}

/// A text that ends in an ellipsis where it would be wider.
pub fn cut_text(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(text.into(), TextFormat::simple(font, color));
    job.wrap = TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.painter().layout_job(job)
}

/// Some text, in as many lines as it takes.
pub fn paragraph(ui: &mut Ui, text: &str, font: FontId, color: Color32, width: f32) {
    let galley = ui.painter().layout(text.into(), font, color, width);
    let (_, rect) = ui.allocate_space(vec2(width, galley.size().y.ceil()));
    ui.painter().galley(rect.min, galley, color);
}

pub fn label(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.into(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size().ceil(), Sense::HOVER);
    ui.painter().galley(rect.min, galley, color);
    response
}

/// Small and grey.
pub fn note(ui: &mut Ui, text: &str) {
    label(ui, text, small_font(), MUTED);
}

/// Says what the things to its right are.
pub fn title(ui: &mut Ui, text: &str, width: f32) {
    let (_, rect) = ui.allocate_space(vec2(width, ROW_HEIGHT));
    write(ui, rect, Align2::LEFT_CENTER, text, small_font(), MUTED);
}

/// Things side by side.
pub fn row<R>(ui: &mut Ui, gap: f32, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), height);
    let shown = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing = vec2(gap, 0.0);
        ui.set_min_height(height);
        add(ui)
    });
    shown.inner
}

/// Things under each other.
pub fn column<R>(ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let shown = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, gap);
        add(ui)
    });
    shown.inner
}

/// Something on a plate, or sunken into one.
pub fn framed<R>(ui: &mut Ui, face: Face, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    let back = ui.painter().add(Shape::Noop);
    let shown = Frame::new().inner_margin(margin).show(ui, add);
    ui.painter().set(back, face.shape(shown.response.rect));
    shown.inner
}

/// The dark ground of lists.
pub fn well<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    framed(ui, Face::sunken(SUNKEN), Margin::symmetric(8, 2), add)
}

/// The light ground of vehicles.
pub fn siding_face() -> Face {
    Face::sunken(DAYLIGHT)
}

/// Buttons in a row of which one is chosen, named after the key and their number. Returns the one
/// that is clicked.
pub fn choice<T: AsRef<str>>(
    ui: &mut Ui,
    key: &str,
    captions: &[T],
    chosen: Option<usize>,
    tooltips: &[String],
) -> Option<usize> {
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for (i, caption) in captions.iter().enumerate() {
            let name = format!("{key}{i}");
            let tooltip = tooltips.get(i).map_or("", String::as_str);
            let button = Button::text(&name, caption.as_ref()).tooltip(tooltip).pressed(chosen == Some(i));
            if button.show(ui).clicked() {
                picked = Some(i);
            }
        }
    });
    picked
}

/// The width such a row takes.
pub fn choice_width<T: AsRef<str>>(ui: &Ui, captions: &[T]) -> f32 {
    let buttons = captions.iter().map(|caption| Button::text("", caption.as_ref()).width(ui) + 1.0);
    buttons.sum::<f32>() - 1.0
}

/// How writing came out.
pub enum Written {
    /// Nothing to do yet.
    Not,
    /// Enter was pressed.
    Submitted,
    /// Something else was clicked.
    Left,
}

/// A line to write in. It is the only thing that takes the keyboard, and gives it back when done.
pub fn entry(ui: &mut Ui, name: &str, text: &mut String, hint: &str, longest: usize, width: f32) -> Written {
    let (_, rect) = ui.allocate_space(vec2(width, ROW_HEIGHT));
    ui.painter().add(Face::sunken(SUNKEN).shape(rect));
    let id = Id::new(name);
    let edit = TextEdit::singleline(text)
        .id(id)
        .frame(Frame::NONE)
        .font(text_font())
        .text_color(IVORY)
        .char_limit(longest)
        .hint_text(bevy_egui::egui::RichText::new(hint).color(MUTED.gamma_multiply(0.6)))
        .margin(Margin::ZERO)
        .vertical_align(Align::Center)
        .desired_width(width - 16.0);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 2.0))));
    let response = inner.add_sized(rect.shrink2(vec2(8.0, 2.0)).size(), edit);
    if response.gained_focus() {
        select_all(ui, id, text);
    }
    if response.has_focus() {
        let edge = bevy_egui::egui::Stroke::new(1.0, IVORY);
        ui.painter().rect_stroke(rect, 0.0, edge, bevy_egui::egui::StrokeKind::Inside);
    }
    if !response.lost_focus() {
        Written::Not
    } else if ui.input(|input| input.key_pressed(bevy_egui::egui::Key::Enter)) {
        Written::Submitted
    } else {
        Written::Left
    }
}

/// A line that shows a value and lets the player write another one. `draft` holds what is being written, with the name of
/// the line, so that the old value does not come back meanwhile. Returns what was written if it is new.
pub fn field(
    ui: &mut Ui,
    name: &str,
    value: &str,
    hint: &str,
    longest: usize,
    width: f32,
    draft: &mut Option<(String, String)>,
) -> Option<String> {
    let id = Id::new(name);
    let is_written = ui.memory(|memory| memory.has_focus(id));
    let mut text = match draft {
        Some((of, text)) if of == name && is_written => text.clone(),
        _ => value.to_owned(),
    };
    let outcome = entry(ui, name, &mut text, hint, longest, width);
    if !matches!(outcome, Written::Not) {
        // If something else took the focus before this was drawn, what was written is only remembered.
        let remembered = draft.take_if(|(of, _)| of == name).map(|(_, text)| text);
        return if is_written { Some(text) } else { remembered }.filter(|text| text != value);
    }
    if ui.memory(|memory| memory.has_focus(id)) {
        *draft = Some((name.to_owned(), text));
    }
    None
}

/// Buttons for things with a number, in as many lines as they take. Each is named after the key and its number.
/// Returns the one that is clicked.
pub fn wrapped_choice(ui: &mut Ui, key: &str, all: &[(i32, &str)], chosen: Option<i32>, width: f32) -> Option<i32> {
    let mut picked = None;
    // As many in each line as there is room for.
    let mut rest = all;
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
                    let name_of_button = format!("{key}{id}");
                    if Button::text(&name_of_button, name).pressed(chosen == Some(*id)).show(ui).clicked() {
                        picked = Some(*id);
                    }
                }
            });
            rest = further;
        }
    });
    picked
}

fn select_all(ui: &Ui, id: Id, text: &str) {
    use bevy_egui::egui::text::{CCursor, CCursorRange};
    if let Some(mut state) = TextEdit::load_state(ui.ctx(), id) {
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(all));
        TextEdit::store_state(ui.ctx(), id, state);
    }
}

/// A dark line between the parts of a list.
pub fn separator(ui: &mut Ui) {
    const HEIGHT: f32 = 4.0;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
    let line = Rect::from_min_size(pos2(rect.min.x, rect.center().y.floor()), vec2(rect.width(), 1.0));
    ui.painter().rect_filled(line, 0.0, darkened(PLATE, 0.4));
}

/// How large a vehicle is with so many pixels per metre.
pub fn size_of(vehicle: Vehicle, scale: f32) -> Vec2 {
    (vec2(vehicle.length, PICTURE_HEIGHT) * scale).ceil()
}

pub fn draw_vehicle(ui: &Ui, pictures: &Pictures, car: &Car, rect: Rect) {
    ui.painter().image(pictures.vehicle(car), rect, WHOLE, Color32::WHITE);
}
