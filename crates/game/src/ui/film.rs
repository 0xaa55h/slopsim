//! What is over a film: black bars, with the train's news, the speed of time and the choice of shots in
//! the lower one.

use super::info::describe;
use super::pictures::Pictures;
use super::strip::time_button;
use super::theme::{IVORY, text_font};
use super::widgets::{Button, ROW_HEIGHT, choice, choice_width, cut_text};
use crate::clock::{Clock, TIME_SPEEDS};
use crate::film::{Film, Shot};
use crate::keys::{Action, Keys};
use crate::tools::Wish;
use bevy_egui::egui::{Align, Area, Color32, Context, Id, LayerId, Layout, Order, Rect, UiBuilder, pos2, vec2};
use sim::trains::Fleet;

const BAR_HEIGHT: f32 = 42.0;
const MARGIN: f32 = 8.0;
const GAP: f32 = 10.0;
const TIME_BUTTON: f32 = 32.0;

const SHOTS: [(&str, &str); Shot::ALL.len()] = [
    ("Střih", "Střídá všechny pohledy (1)"),
    ("Strojvedoucí", "Z kabiny lokomotivy (2)"),
    ("Za vlakem", "Zezadu shora (3)"),
    ("Z boku", "Jede vedle lokomotivy (4)"),
    ("U trati", "Čeká na vlak u koleje (5)"),
    ("Dron", "Krouží kolem vlaku (6)"),
];

pub fn show_film(
    ctx: &Context,
    pictures: &Pictures,
    film: &Film,
    clock: &Clock,
    fleet: &Fleet,
    keys: &Keys,
    wishes: &mut Vec<Wish>,
) {
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Background, Id::new("FilmBars")));
    let top = Rect::from_min_size(screen.min, vec2(screen.width(), BAR_HEIGHT));
    let bottom = Rect::from_min_max(pos2(screen.min.x, screen.max.y - BAR_HEIGHT), screen.max);
    if film.is_curtain_closed() {
        painter.rect_filled(screen, 0.0, Color32::BLACK);
    }
    painter.rect_filled(top, 0.0, Color32::BLACK);
    painter.rect_filled(bottom, 0.0, Color32::BLACK);

    let captions = SHOTS.map(|(name, _)| name);
    let tooltips = SHOTS.map(|(_, help)| help.to_string());
    let chosen = Shot::ALL.iter().position(|shot| film.shot() == Some(*shot));
    let row = bottom.shrink(MARGIN);
    Area::new(Id::new("Film")).order(Order::Middle).fade_in(false).fixed_pos(bottom.min).show(ctx, |ui| {
        ui.set_min_size(bottom.size());
        let mut ui = ui.new_child(UiBuilder::new().max_rect(row).layout(Layout::left_to_right(Align::Center)));
        ui.spacing_mut().item_spacing = vec2(GAP, 0.0);
        let tooltip = format!("Esc nebo {}", keys.letter(Action::Film));
        let leave = Button::text("LeaveFilm", "Zpět do hry").tooltip(&tooltip);
        // Next to each other, with a pixel between them.
        let times = TIME_SPEEDS.len() as f32 * (TIME_BUTTON + 1.0) - 1.0;
        let room = row.width() - times - choice_width(&ui, &captions) - leave.width(&ui) - 3.0 * GAP;
        if let Some(train) = film.train().and_then(|id| fleet.trains().get(&id)) {
            let news = format!("{}: {}", fleet.name_of(train), describe(fleet, train, fleet.distance_left(train)));
            let text = cut_text(&ui, &news, text_font(), IVORY, room);
            let place = pos2(row.min.x, row.center().y - text.size().y / 2.0).round();
            ui.painter().galley(place, text, IVORY);
        }
        ui.add_space(room + GAP);
        let (_, place) = ui.allocate_space(vec2(times, ROW_HEIGHT));
        for i in 0..TIME_SPEEDS.len() {
            let corner = place.min + vec2(i as f32 * (TIME_BUTTON + 1.0), 0.0);
            let button = Rect::from_min_size(corner, vec2(TIME_BUTTON, ROW_HEIGHT));
            // Without Shift the digits choose the shots.
            time_button(&mut ui, pictures, clock, i, "Shift+", button, wishes);
        }
        if let Some(shot) = choice(&mut ui, "Shot", &captions, chosen, &tooltips) {
            wishes.push(Wish::Shoot(Shot::ALL[shot]));
        }
        if leave.show(&mut ui).clicked() {
            wishes.push(Wish::LeaveFilm);
        }
    });
}
