//! The track of a station as on a dispatcher's panel, with what goes on there now.

use super::full_name_of;
use super::theme::{GOING, INK, IVORY, MUTED, SUNKEN, WAITING, WINE, lightened, small_font};
use super::widgets::explain;
use crate::tools::Wish;
use bevy_egui::egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use sim::math::{Vec2 as Point, vec2 as point};
use sim::signals::{Lamp, SignalAspect, TrackSignal};
use sim::stations::StationLayout;
use sim::trains::{Fleet, Train};
use std::collections::{HashMap, HashSet};

const FREE: Color32 = Color32::from_rgb(0x9a, 0xa4, 0xa8);
const TAKEN: Color32 = Color32::from_rgb(0xe8, 0x5d, 0x4f);
const PLATFORM: Color32 = Color32::from_rgb(0xb0, 0x8d, 0x62);
const SHUNTING: Color32 = Color32::from_rgb(0x6f, 0xa8, 0xee);
/// Smaller ones have no lettering, as it would run together.
const READABLE: f32 = 0.6;
/// Pixels from the mouse to what it picks.
const PICK: f32 = 9.0;

/// The whole diagram at this scale. A click on something shows it on the map.
pub fn show_diagram(
    ui: &mut Ui,
    name: &str,
    fleet: &Fleet,
    station: &StationLayout,
    scale: f32,
    wishes: &mut Vec<Wish>,
) {
    let drawing = &station.diagram;
    let (_, rect) = ui.allocate_space(vec2(drawing.size.x, drawing.size.y) * scale);
    let at = |place: Point| rect.min + vec2(place.x, place.y) * scale;
    let (network, control) = (fleet.network(), fleet.control());
    let routed: HashSet<i32> =
        control.routes().iter().flat_map(|route| route.path.iter().map(|way| way.segment_id)).collect();
    let trains: HashMap<i32, &Train> =
        fleet.trains().values().flat_map(|train| train.segments().map(move |segment| (segment, train))).collect();

    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let wide = (3.0 * scale).max(1.2);
    for platform in &drawing.platforms {
        let aside = vec2(0.0, platform.side * 8.0 * scale);
        let ends = [at(platform.from) + aside, at(platform.to) + aside];
        painter.line_segment(ends, Stroke::new((5.0 * scale).max(2.0), PLATFORM));
    }
    // What is taken lies over the rest, where several pieces meet.
    let mut pieces: Vec<_> = drawing
        .pieces
        .iter()
        .map(|piece| {
            let id = piece.segment_id;
            let (order, color) = if control.is_occupied(id) {
                (2, TAKEN)
            } else if routed.contains(&id) {
                (1, GOING)
            } else {
                (0, FREE)
            };
            (order, color, piece)
        })
        .collect();
    pieces.sort_by_key(|(order, ..)| *order);
    for (order, color, piece) in &pieces {
        let points: Vec<Pos2> = piece.points.iter().map(|point| at(*point)).collect();
        painter.add(Shape::line(points, Stroke::new(wide * if *order > 0 { 1.5 } else { 1.0 }, *color)));
    }
    for drawn in &drawing.signals {
        let Some(signal) = network.signals().get(&drawn.id) else { continue };
        painter.add(symbol_of(
            at(place_of(drawn)),
            drawn.is_onward,
            scale,
            color_of(signal, &control.aspect_of(signal)),
        ));
    }
    if scale >= READABLE {
        write_names(ui, fleet, station, &trains, &at, scale);
    }

    let response = ui.interact(rect, Id::new(name), Sense::CLICK);
    let Some(mouse) = response.hover_pos() else { return };
    let mouse = point(mouse.x - rect.min.x, mouse.y - rect.min.y) / scale;
    let reach = PICK / scale.min(1.0);
    let nearest = drawing.signals.iter().map(|drawn| (place_of(drawn).distance(mouse), drawn.id));
    let nearest = nearest.filter(|(away, _)| *away < reach * 0.8).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, id)) = nearest
        && let Some(signal) = network.signals().get(&id)
    {
        explain(&response, &format!("{}: {}", full_name_of(fleet, signal), control.aspect_of(signal).describe()));
        if response.clicked() {
            wishes.push(Wish::ShowSignal(id));
        }
        return;
    }
    let away = |points: &[Point]| {
        points.windows(2).map(|pair| distance_to(mouse, pair[0], pair[1])).fold(f32::INFINITY, f32::min)
    };
    let nearest = drawing.pieces.iter().map(|piece| (away(&piece.points), piece.segment_id));
    let nearest = nearest.filter(|(away, _)| *away < reach).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, segment)) = nearest else { return };
    let track = control.names().track(segment).map_or_else(|| "Kolej bez čísla".into(), |name| format!("Kolej {name}"));
    let train = trains.get(&segment);
    let state = match train {
        Some(train) => fleet.name_of(train),
        None if control.is_occupied(segment) => "obsazená".into(),
        None if routed.contains(&segment) => "postavená cesta".into(),
        None => "volná".into(),
    };
    explain(&response, &format!("{track}: {state}"));
    if response.clicked() {
        wishes.push(match train {
            Some(train) => Wish::ShowCar(train.id(), train.cars()[0].id),
            None => Wish::ShowTrack(segment),
        });
    }
}

/// Beside the track, to the right of those it is for.
fn place_of(drawn: &sim::stations::diagram::DrawnSignal) -> Point {
    drawn.at + point(0.0, if drawn.is_onward { 7.5 } else { -7.5 })
}

/// An arrowhead that points the way trains go.
fn symbol_of(middle: Pos2, is_onward: bool, scale: f32, color: Color32) -> Shape {
    let size = (4.5 * scale).max(2.2);
    let ahead = if is_onward { size } else { -size };
    let corners = vec![middle + vec2(ahead, 0.0), middle + vec2(-ahead, size), middle + vec2(-ahead, -size)];
    Shape::convex_polygon(corners, color, Stroke::new(1.0, INK))
}

fn color_of(signal: &TrackSignal, aspect: &SignalAspect) -> Color32 {
    let is_lit = |lamp: Lamp| lamp != Lamp::Off;
    if is_lit(aspect.white) {
        IVORY
    } else if is_lit(aspect.red) {
        TAKEN
    } else if is_lit(aspect.green) {
        GOING
    } else if is_lit(aspect.upper_yellow) || is_lit(aspect.lower_yellow) {
        WAITING
    } else if is_lit(aspect.blue) || signal.kind == sim::signals::SignalType::Shunting {
        SHUNTING
    } else {
        MUTED
    }
}

/// The numbers of tracks, or the trains that stand there.
fn write_names(
    ui: &Ui,
    fleet: &Fleet,
    station: &StationLayout,
    trains: &HashMap<i32, &Train>,
    at: &impl Fn(Point) -> Pos2,
    scale: f32,
) {
    let font = FontId::proportional((small_font().size * scale).clamp(10.0, 14.0));
    let write = |middle: Pos2, text: &str, color: Color32, back: Color32| {
        let galley = ui.painter().layout_no_wrap(text.into(), font.clone(), color);
        let place =
            Align2::CENTER_CENTER.align_size_within_rect(galley.size(), Rect::from_center_size(middle, Vec2::ZERO));
        ui.painter().rect_filled(place.expand2(vec2(3.0, 0.0)), 0.0, back);
        ui.painter().galley(place.min, galley, color);
        place.width() + 6.0
    };
    let mut written: HashSet<i32> = HashSet::new();
    for drawn in &station.diagram.names {
        let taken = station.tracks.iter().find(|track| track.name == drawn.name);
        let train = taken.and_then(|track| track.segments.iter().find_map(|segment| trains.get(segment)));
        let middle = at(drawn.at);
        let width = write(middle, &drawn.name, IVORY, SUNKEN);
        if let Some(train) = train.filter(|train| written.insert(train.id())) {
            let name = fleet.name_of(train);
            let room = ui.painter().layout_no_wrap(name.clone(), font.clone(), IVORY).size().x + 8.0;
            if drawn.width * scale / 2.0 > width / 2.0 + room {
                write(pos2(middle.x + (width + room) / 2.0 + 2.0, middle.y), &name, IVORY, lightened(WINE, 0.1));
            }
        }
    }
}

/// The middle of the numbered tracks, from its corner.
pub fn middle_of(station: &StationLayout) -> Vec2 {
    let names = &station.diagram.names;
    let sum: Point = names.iter().map(|drawn| drawn.at).sum();
    let middle = if names.is_empty() { station.diagram.size / 2.0 } else { sum / names.len() as f32 };
    vec2(middle.x, middle.y)
}

fn distance_to(mouse: Point, from: Point, to: Point) -> f32 {
    let way = to - from;
    let share =
        if way.length_squared() > 0.0 { ((mouse - from).dot(way) / way.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    mouse.distance(from + way * share)
}
