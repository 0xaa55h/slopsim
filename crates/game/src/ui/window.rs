//! Windows with a title bar to drag them by and a button that closes them.

use super::pictures::Pictures;
use super::theme::{Face, IVORY, PLATE, WINE, bold_font};
use super::widgets::{Button, Style, write};
use bevy_egui::egui::{
    Align, Align2, Area, Context, CursorIcon, Id, Layout, Order, Pos2, Rangef, Rect, Sense, Shape, Ui, UiBuilder, pos2,
    vec2,
};

/// The menus along the top of the screen, which windows stay clear of.
pub const STRIP_HEIGHT: f32 = 28.0;
const FROM_EDGE: f32 = 8.0;
const TITLE_HEIGHT: f32 = 24.0;
const BUTTON: f32 = 22.0;
const EDGE: f32 = 1.0;
const MARGIN: f32 = 7.0;
/// Between the parts of a window.
pub const GAP: f32 = 6.0;

/// Before it is known.
const USUAL_WIDTH: f32 = 320.0;

/// Remembers where the tray is in this frame, or that there is none.
pub fn set_tray(ctx: &Context, tray: Option<Rect>) {
    ctx.data_mut(|data| data.insert_temp(Id::new("TrayPlace"), tray));
}

fn tray_of(ctx: &Context) -> Option<Rect> {
    ctx.data(|data| data.get_temp::<Option<Rect>>(Id::new("TrayPlace"))).flatten()
}

#[derive(Clone, Copy)]
pub struct Window<'a> {
    pub name: &'static str,
    pub title: &'a str,
    /// It keeps to the right side of the screen until the player moves it.
    pub is_on_right: bool,
}

impl Window<'_> {
    /// Returns whether it is to be closed.
    pub fn show(self, ctx: &Context, pictures: &Pictures, add: impl FnOnce(&mut Ui)) -> bool {
        let id = Id::new(self.name);
        let screen = ctx.content_rect();
        let room = Rect::from_min_max(screen.min + vec2(0.0, STRIP_HEIGHT), screen.max);
        let area = Area::new(id).order(Order::Middle).fade_in(false).constrain_to(room);
        // Where the player has moved it.
        let area = match ctx.data(|data| data.get_temp::<Pos2>(id)) {
            Some(place) => area.current_pos(place),
            None => {
                let width = ctx.memory(|memory| memory.area_rect(id)).map_or(USUAL_WIDTH, |rect| rect.width());
                let (pivot, x) = if self.is_on_right {
                    (Align2::RIGHT_TOP, room.max.x - FROM_EDGE)
                } else {
                    (Align2::LEFT_TOP, room.min.x + FROM_EDGE)
                };
                let left = if self.is_on_right { x - width } else { x };
                // Under the tray where both would be in one place.
                let tray = tray_of(ctx).filter(|tray| tray.x_range().intersects(Rangef::new(left, left + width)));
                let top = tray.map_or(room.min.y, |tray| tray.max.y);
                area.pivot(pivot).current_pos(pos2(x, top + FROM_EDGE))
            }
        };
        area.show(ctx, |ui| self.fill(ui, pictures, add)).inner
    }

    fn fill(self, ui: &mut Ui, pictures: &Pictures, add: impl FnOnce(&mut Ui)) -> bool {
        let back = ui.painter().add(Shape::Noop);
        let corner = ui.next_widget_position();
        let inside = corner + vec2(EDGE + MARGIN, EDGE + TITLE_HEIGHT + MARGIN);
        let most = Rect::from_min_size(inside, vec2(f32::INFINITY, f32::INFINITY));
        let mut body = ui.new_child(UiBuilder::new().max_rect(most).layout(Layout::top_down(Align::Min)));
        body.spacing_mut().item_spacing = vec2(0.0, GAP);
        add(&mut body);
        let whole = Rect::from_min_max(corner, (body.min_rect().max + vec2(MARGIN + EDGE, MARGIN + EDGE)).round());
        ui.advance_cursor_after_rect(whole);
        ui.painter().set(back, Face::raised(PLATE).shape(whole));

        let edge = vec2(EDGE, EDGE);
        let bar = Rect::from_min_size(corner + edge, vec2(whole.width() - 2.0 * EDGE, TITLE_HEIGHT));
        let grip = ui.interact(bar, Id::new(self.name).with("grip"), Sense::DRAG).on_hover_cursor(CursorIcon::Move);
        if grip.dragged() {
            let place = whole.min + grip.drag_delta();
            ui.data_mut(|data| data.insert_temp(Id::new(self.name), place));
        }
        ui.painter().add(Face::raised(WINE).shape(bar));
        write(ui, bar, Align2::CENTER_CENTER, self.title, bold_font(), IVORY);
        let name = format!("Close{}", self.name);
        let close = Button::icon(&name, pictures.icon("close"), BUTTON, "Zavřít (Esc)").style(Style::Title);
        close.show_at(ui, Rect::from_min_size(bar.min + edge, vec2(BUTTON + 4.0, BUTTON))).clicked()
    }
}
