//! A train from the side, to scale, its first vehicle on the left. Scrolls if it is longer than
//! there is room.

use super::info::load_of;
use super::pictures::Pictures;
use super::widgets::{Button, PICTURE_HEIGHT, Style, draw_vehicle, siding_face, size_of};
use bevy_egui::egui::{Align, Layout, ScrollArea, Ui, UiBuilder, vec2};
use sim::trains::Car;

const COUPLER: f32 = 18.0;

pub struct Consist<'a> {
    /// Tells trains apart that are shown at once.
    pub name: &'static str,
    pub cars: &'a [Car],
    /// Pixels per metre.
    pub scale: f32,
    pub width: f32,
    /// What a click on a vehicle does.
    pub help: &'static str,
    /// The vehicle that is marked, and whether to scroll to it.
    pub marked: Option<usize>,
    pub shows_marked: bool,
    /// Whether there are buttons between the vehicles that uncouple them, and why they cannot be used now.
    pub couplers: Option<Option<&'static str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clicked {
    Car(usize),
    /// The coupling before this one.
    Coupler(usize),
}

impl Consist<'_> {
    pub fn show(self, ui: &mut Ui, pictures: &Pictures) -> Option<Clicked> {
        let height = PICTURE_HEIGHT * self.scale + 24.0;
        let (_, rect) = ui.allocate_space(vec2(self.width, height));
        ui.painter().add(siding_face().shape(rect));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(4.0, 3.0))));
        let mut clicked = None;
        let scroll = ScrollArea::horizontal().id_salt(self.name).auto_shrink(false);
        scroll.show(&mut inner, |ui| {
            // The bar to scroll with takes the space below.
            let height = (PICTURE_HEIGHT * self.scale).max(if self.couplers.is_some() { COUPLER } else { 0.0 });
            let size = vec2(ui.available_width(), height);
            ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for (i, car) in self.cars.iter().enumerate() {
                    if i > 0
                        && let Some(problem) = self.couplers
                        && !self.cars[i - 1].is_joined_to(car)
                    {
                        let name = format!("Uncouple{i}");
                        let tooltip = problem.unwrap_or("Rozpojit tady");
                        let button = Button::icon(&name, pictures.icon("uncouple"), COUPLER, tooltip);
                        if button.icon_size(COUPLER - 2.0).enabled(problem.is_none()).show(ui).clicked() {
                            clicked = Some(Clicked::Coupler(i));
                        }
                    }
                    if self.car(ui, pictures, i, car) {
                        clicked = Some(Clicked::Car(i));
                    }
                }
            });
        });
        clicked
    }

    fn car(&self, ui: &mut Ui, pictures: &Pictures, i: usize, car: &Car) -> bool {
        let number = if car.id > 0 { format!("Vůz {}: ", car.id) } else { String::new() };
        let load = load_of(car).map_or_else(String::new, |load| format!("\n{load}"));
        let help = if self.help.is_empty() { String::new() } else { format!("\n{}", self.help) };
        let tooltip = format!("{number}{}\n{}{load}{help}", car.vehicle.name(), car.vehicle.specification());
        let (_, rect) = ui.allocate_space(size_of(car.vehicle, self.scale));
        let is_marked = self.marked == Some(i);
        let name = format!("{}Car{i}", self.name);
        let button = Button::new(&name, rect.size()).style(Style::Car).pressed(is_marked).tooltip(&tooltip);
        let response = button.show_at(ui, rect);
        draw_vehicle(ui, pictures, car, rect);
        if is_marked && self.shows_marked {
            ui.scroll_to_rect(rect, None);
        }
        response.clicked()
    }
}
