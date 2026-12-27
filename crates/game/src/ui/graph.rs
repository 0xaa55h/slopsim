//! The train graph: when trains are where on a line, by their timetables and in fact.

use super::pictures::Pictures;
use super::theme::{INK, IVORY, MUTED, small_font};
use super::widgets::{Button, ROW_HEIGHT, choice_width, explain_at_mouse, note, row, well, wrapped_choice};
use super::window::{BAR_HEIGHT, Window};
use crate::tools::Wish;
use bevy_egui::egui::epaint::TextShape;
use bevy_egui::egui::{Color32, Context, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use sim::trains::{Fleet, PassedStop, Role, ServedLine, Timetable, Train, show_minute};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Minutes that can be chosen to be shown, and their captions.
const SPANS: [(i32, &str); 4] = [(60, "1 h"), (180, "3 h"), (480, "8 h"), (1440, "Celý den")];
const USUAL_SPAN: f64 = 180.0;
const LEAST_SPAN: f64 = 20.0;
const DAY: f64 = 1440.0;
/// Where the present is while the graph moves with it.
const NOW_AT: f64 = 0.35;
/// Minutes between the lines of the grid that have their time written above.
const STEPS: [i64; 7] = [5, 10, 20, 30, 60, 120, 240];
/// Pixels between them.
const STEP: f64 = 58.0;
const TIMES_HEIGHT: f32 = 20.0;
/// Pixels from the first and the last station to the edge.
const PADDING: f32 = 16.0;
/// However near they are to each other.
const LEAST_GAP: f32 = 34.0;
/// Pixels from the mouse to the line it picks.
const PICK: f32 = 8.0;
/// Between the numbers of trains.
const BETWEEN_NUMBERS: f32 = 13.0;

const GROUND: Color32 = INK;
const GRID: Color32 = Color32::from_rgb(0x34, 0x3b, 0x40);
const HOUR: Color32 = Color32::from_rgb(0x4d, 0x57, 0x5e);

/// The kinds of trains that have a colour. These three can also be told apart with any colour blindness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Express,
    Local,
    Freight,
    Other,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Express, Self::Local, Self::Freight, Self::Other];

    fn of(fleet: &Fleet, timetable: &Timetable) -> Self {
        let categories = fleet.categories();
        match categories.get(timetable.category).and_then(|category| category.role) {
            Some(Role::Passenger) => return Self::Local,
            Some(Role::Freight) => return Self::Freight,
            Some(_) => return Self::Other,
            None => {}
        }
        // By their numbers, as the player can change their names and their order.
        match timetable.category {
            1..=8 => Self::Express,
            9 => Self::Local,
            _ => Self::Other,
        }
    }

    fn color(self) -> Color32 {
        match self {
            Self::Express => Color32::from_rgb(0x39, 0x87, 0xe5),
            Self::Local => Color32::from_rgb(0xc9, 0x85, 0x00),
            Self::Freight => Color32::from_rgb(0xd5, 0x51, 0x81),
            Self::Other => Color32::from_rgb(0x9a, 0xa4, 0xa8),
        }
    }

    fn caption(self) -> &'static str {
        match self {
            Self::Express => "dálkové",
            Self::Local => "osobní a spěšné",
            Self::Freight => "nákladní",
            Self::Other => "ostatní",
        }
    }
}

/// What the window remembers.
#[derive(Debug, Default)]
pub struct GraphWindow {
    pub is_open: bool,
    lines: Vec<ServedLine>,
    /// What the lines were found for.
    known: Option<u64>,
    /// The first and the last station of the line that is shown.
    chosen: Option<(i32, i32)>,
    /// Minutes that are shown, or none for the usual ones.
    span: Option<f64>,
    /// The first of them, or none as long as it moves with the time of day.
    from: Option<f64>,
}

/// A train of a timetable with the points of its planned and its real way, as minutes and stations.
struct Course<'a> {
    timetable: &'a Timetable,
    turn: i64,
    kind: Kind,
    /// In pieces, where it leaves the line in between.
    planned: Vec<Vec<Pos2>>,
    real: Vec<Vec<Pos2>>,
}

/// Turns minutes and metres into places on the screen.
struct Scale {
    plot: Rect,
    from: f64,
    /// Pixels.
    per_minute: f64,
    /// The stations and how far down they are.
    stations: Vec<(i32, f32)>,
}

impl Scale {
    fn new(plot: Rect, line: &ServedLine, from: f64, span: f64) -> Self {
        let gaps: Vec<f32> = line.stations.windows(2).map(|pair| (pair[1].1 - pair[0].1).max(0.0)).collect();
        let whole = gaps.iter().sum::<f32>().max(1.0);
        let room = plot.height() - 2.0 * PADDING;
        let least = LEAST_GAP.min(room / gaps.len().max(1) as f32);
        let rest = room - least * gaps.len() as f32;
        let mut y = plot.min.y + PADDING;
        let mut stations = vec![(line.stations[0].0, y.round())];
        for (gap, (station, _)) in gaps.iter().zip(&line.stations[1..]) {
            y += least + rest * gap / whole;
            stations.push((*station, y.round()));
        }
        Self { plot, from, per_minute: f64::from(plot.width()) / span, stations }
    }

    fn x(&self, minute: f64) -> f32 {
        self.plot.min.x + ((minute - self.from) * self.per_minute) as f32
    }

    fn y(&self, station: i32) -> Option<f32> {
        self.stations.iter().find(|(own, _)| *own == station).map(|(_, y)| *y)
    }

    fn until(&self) -> f64 {
        self.from + f64::from(self.plot.width()) / self.per_minute
    }

    fn minute_at(&self, x: f32) -> f64 {
        self.from + f64::from(x - self.plot.min.x) / self.per_minute
    }

    /// Connects stops, given by their station and when the train is there, for as long as they are on this line.
    fn trace(&self, stops: impl IntoIterator<Item = (i32, f64, f64)>) -> Vec<Vec<Pos2>> {
        let mut pieces = vec![Vec::new()];
        for (station, arrives, leaves) in stops {
            let Some(y) = self.y(station) else {
                pieces.push(Vec::new());
                continue;
            };
            let piece = pieces.last_mut().expect("there is always one");
            piece.push(pos2(self.x(arrives), y));
            if leaves > arrives {
                piece.push(pos2(self.x(leaves), y));
            }
        }
        pieces.retain(|piece| piece.len() > 1);
        pieces
    }
}

impl GraphWindow {
    /// Returns whether it is to be closed.
    pub fn show(&mut self, ctx: &Context, pictures: &Pictures, fleet: &Fleet, wishes: &mut Vec<Wish>) -> bool {
        self.find_lines(fleet);
        let window = Window { name: "Graph", title: "Grafikon", is_on_right: false };
        window.show(ctx, pictures, |ui| {
            let screen = ctx.content_rect().size();
            let width = (screen.x - 44.0).max(400.0);
            ui.set_width(width);
            if self.lines.is_empty() {
                well(ui, |ui| {
                    note(ui, "Zatím není co kreslit. Grafikon ukáže tratě, po kterých jezdí vlaky");
                    note(ui, "podle jízdních řádů aspoň o dvou stanicích.");
                });
                return;
            }
            let line = self.choose_line(ui, fleet, width);
            self.show_controls(ui);
            let below = ui.next_widget_position().y - ctx.content_rect().min.y;
            let height = (screen.y - BAR_HEIGHT - below - 24.0).max(200.0);
            self.show_plot(ui, fleet, &line, vec2(width, height), wishes);
        })
    }

    /// Looks for the lines again if the track or the stations of a timetable have changed.
    fn find_lines(&mut self, fleet: &Fleet) {
        let mut hasher = DefaultHasher::new();
        fleet.network().revision().hash(&mut hasher);
        for timetable in fleet.timetables().values() {
            (timetable.id, timetable.period(), timetable.goes_back).hash(&mut hasher);
            timetable.calls.iter().for_each(|call| call.station.hash(&mut hasher));
            timetable.find_problem().is_some().hash(&mut hasher);
        }
        let found = Some(hasher.finish());
        if self.known != found {
            self.known = found;
            self.lines = fleet.served_lines();
        }
    }

    fn choose_line(&mut self, ui: &mut Ui, fleet: &Fleet, width: f32) -> ServedLine {
        let name = |station: i32| fleet.station_named(station).unwrap_or("Zrušená stanice");
        let ends = |line: &ServedLine| (line.stations[0].0, line.stations[line.stations.len() - 1].0);
        let captions: Vec<String> = self
            .lines
            .iter()
            .map(|line| {
                let (first, last) = ends(line);
                let is_same = |other: &&ServedLine| ends(other) == (first, last) || ends(other) == (last, first);
                let via = if self.lines.iter().filter(is_same).count() > 1 && line.stations.len() > 2 {
                    format!(" přes {}", name(line.stations[line.stations.len() / 2].0))
                } else {
                    String::new()
                };
                format!("{} – {}{via}", name(first), name(last))
            })
            .collect();
        let index = self.lines.iter().position(|line| Some(ends(line)) == self.chosen).unwrap_or(0);
        let all: Vec<(i32, &str)> = (0..).zip(captions.iter().map(String::as_str)).collect();
        let picked = wrapped_choice(ui, "GraphLine", &all, Some(index as i32), width);
        let line = &self.lines[picked.map_or(index, |picked| picked as usize)];
        if picked.is_some() {
            self.chosen = Some(ends(line));
        }
        line.clone()
    }

    fn show_controls(&mut self, ui: &mut Ui) {
        row(ui, 6.0, ROW_HEIGHT, |ui| {
            let tooltip = "Graf se posouvá s časem. Tažením ho posuneš jinam, kolečkem změníš měřítko";
            let now = Button::text("GraphNow", "Teď").tooltip(tooltip).pressed(self.from.is_none());
            if now.show(ui).clicked() {
                self.from = None;
            }
            let span = self.span.unwrap_or(USUAL_SPAN);
            let captions = SPANS.map(|(_, caption)| caption);
            ui.allocate_ui(vec2(choice_width(ui, &captions), ROW_HEIGHT), |ui| {
                let chosen = SPANS.iter().map(|(minutes, _)| *minutes).find(|own| f64::from(*own) == span);
                if let Some(minutes) = wrapped_choice(ui, "GraphSpan", &SPANS, chosen, f32::INFINITY) {
                    // What is in the middle stays there.
                    self.from = self.from.map(|from| from + (span - f64::from(minutes)) / 2.0);
                    self.span = Some(f64::from(minutes));
                }
            });
            ui.add_space(6.0);
            for kind in Kind::ALL {
                sample(ui, Stroke::new(2.5, kind.color()), kind.caption());
            }
            ui.add_space(6.0);
            sample(ui, Stroke::new(1.3, MUTED), "plán");
            sample(ui, Stroke::new(3.0, MUTED), "skutečnost");
        });
    }

    fn show_plot(&mut self, ui: &mut Ui, fleet: &Fleet, line: &ServedLine, size: Vec2, wishes: &mut Vec<Wish>) {
        let (_, rect) = ui.allocate_space(size);
        let names: Vec<_> = line
            .stations
            .iter()
            .map(|(station, _)| {
                let name = fleet.station_named(*station).unwrap_or("Zrušená stanice");
                ui.painter().layout_no_wrap(name.into(), small_font(), IVORY)
            })
            .collect();
        let widest = names.iter().map(|name| name.size().x).fold(0.0, f32::max).ceil();
        let plot = Rect::from_min_max(rect.min + vec2(widest + 10.0, TIMES_HEIGHT), rect.max);
        let response = ui.interact(plot, Id::new("GraphPlot"), Sense::click_and_drag());
        let now = fleet.time().seconds() as f64 / 60.0;
        self.move_view(ui, &response, plot, now);
        let span = self.span.unwrap_or(USUAL_SPAN);
        let scale = Scale::new(plot, line, self.from.unwrap_or(now - span * NOW_AT), span);

        ui.painter().rect_filled(plot, 0.0, GROUND);
        draw_grid(ui, &scale, rect);
        for (name, (_, y)) in names.into_iter().zip(&scale.stations) {
            let place = pos2(plot.min.x - 8.0 - name.size().x, y - name.size().y / 2.0);
            ui.painter().galley(place.round(), name, IVORY);
        }

        let courses = courses(fleet, &scale, now);
        let painter = ui.painter().with_clip_rect(plot.intersect(ui.clip_rect()));
        let mouse = response.hover_pos().filter(|_| !response.dragged());
        let nearest = mouse.and_then(|mouse| {
            let away = |course: &Course| {
                let pieces = course.planned.iter().chain(&course.real);
                pieces.map(|piece| distance_to(mouse, piece)).fold(f32::INFINITY, f32::min)
            };
            let all = courses.iter().enumerate().map(|(i, course)| (away(course), i));
            all.filter(|(away, _)| *away < PICK).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i)
        });
        let draw = |course: &Course, color: Color32| {
            for piece in &course.planned {
                painter.add(Shape::line(piece.clone(), Stroke::new(1.3, color)));
            }
            for piece in &course.real {
                painter.add(Shape::line(piece.clone(), Stroke::new(3.0, color)));
            }
        };
        for (i, course) in courses.iter().enumerate() {
            if nearest != Some(i) {
                draw(course, course.kind.color());
            }
        }
        if let Some(i) = nearest {
            draw(&courses[i], IVORY);
        }
        let x = scale.x(now).round();
        if plot.x_range().contains(x) {
            painter.extend(Shape::dashed_line(
                &[pos2(x, plot.min.y), pos2(x, plot.max.y)],
                Stroke::new(1.0, IVORY),
                5.0,
                4.0,
            ));
        }
        write_numbers(&painter, fleet, &scale, &courses, nearest);

        let Some(mouse) = mouse else { return };
        let Some(course) = nearest.map(|i| &courses[i]) else {
            let text = show_minute(scale.minute_at(mouse.x).floor() as i64);
            let galley = ui.painter().layout_no_wrap(text, small_font(), IVORY);
            let place = pos2(mouse.x - galley.size().x / 2.0, rect.min.y + 1.0);
            let back = Rect::from_min_size(place, galley.size()).expand2(vec2(4.0, 0.0));
            ui.painter().line_segment([pos2(mouse.x, plot.min.y), pos2(mouse.x, plot.max.y)], Stroke::new(1.0, HOUR));
            ui.painter().rect_filled(back, 0.0, INK);
            ui.painter().galley(place, galley, IVORY);
            return;
        };
        explain_at_mouse(&response, &describe(fleet, course));
        if response.clicked() {
            wishes.push(Wish::OpenTimetable(course.timetable.id));
        }
    }

    /// Drags it, or zooms around the mouse.
    fn move_view(&mut self, ui: &Ui, response: &bevy_egui::egui::Response, plot: Rect, now: f64) {
        let span = self.span.unwrap_or(USUAL_SPAN);
        let width = f64::from(plot.width());
        if response.dragged() && response.drag_delta().x != 0.0 {
            let from = self.from.unwrap_or(now - span * NOW_AT);
            self.from = Some(from - f64::from(response.drag_delta().x) * span / width);
        }
        let turned = ui.input(|input| input.smooth_scroll_delta.y);
        if let Some(mouse) = response.hover_pos().filter(|_| turned != 0.0) {
            let zoomed = (span * f64::from(-turned / 200.0).exp()).clamp(LEAST_SPAN, DAY);
            let share = f64::from(mouse.x - plot.min.x) / width;
            self.from = self.from.map(|from| from + (span - zoomed) * share);
            self.span = Some(zoomed);
        }
        // Nothing real is known of what was longer ago, and each day is planned like the one before.
        self.from = self.from.map(|from| from.clamp(now - DAY - 60.0, now + DAY));
    }
}

/// A piece of a line and what it stands for.
fn sample(ui: &mut Ui, stroke: Stroke, caption: &str) {
    let galley = ui.painter().layout_no_wrap(caption.into(), small_font(), MUTED);
    let (_, rect) = ui.allocate_space(vec2(galley.size().x + 26.0, ROW_HEIGHT));
    let y = rect.center().y;
    ui.painter().line_segment([pos2(rect.min.x, y), pos2(rect.min.x + 18.0, y)], stroke);
    ui.painter().galley(pos2(rect.min.x + 23.0, y - galley.size().y / 2.0).round(), galley, MUTED);
}

fn draw_grid(ui: &Ui, scale: &Scale, rect: Rect) {
    let (painter, plot) = (ui.painter(), scale.plot);
    let step = STEPS.into_iter().find(|step| *step as f64 * scale.per_minute >= STEP).unwrap_or(STEPS[6]);
    let mut minute = (scale.from / step as f64).ceil() as i64 * step;
    while (minute as f64) < scale.until() {
        let x = scale.x(minute as f64).round();
        let color = if minute % 60 == 0 { HOUR } else { GRID };
        painter.line_segment([pos2(x, plot.min.y), pos2(x, plot.max.y)], Stroke::new(1.0, color));
        let text = painter.layout_no_wrap(show_minute(minute), small_font(), MUTED);
        let place = pos2(x - text.size().x / 2.0, rect.min.y + 1.0);
        if place.x + text.size().x < plot.max.x {
            painter.galley(place.round(), text, MUTED);
        }
        minute += step;
    }
    for (_, y) in &scale.stations {
        painter.line_segment([pos2(plot.min.x, *y), pos2(plot.max.x, *y)], Stroke::new(1.0, HOUR));
    }
}

/// All trains that are to be seen.
fn courses<'a>(fleet: &'a Fleet, scale: &Scale, now: f64) -> Vec<Course<'a>> {
    let mut courses = Vec::new();
    for timetable in fleet.timetables().values().filter(|timetable| timetable.find_problem().is_none()) {
        let calls = timetable.turn();
        if calls.iter().filter(|call| scale.y(call.station).is_some()).count() < 2 {
            continue;
        }
        let (Some(first), Some(last)) = (calls.first(), calls.last()) else { continue };
        let (period, kind) = (timetable.period(), Kind::of(fleet, timetable));
        // Those that are late are still there after their time.
        let begin = (scale.from as i64 - last.arrival).div_euclid(period);
        let end = (scale.until() as i64 - first.departure).div_euclid(period);
        let known: Vec<(i64, &[PassedStop])> = fleet.passages_of(timetable.id).collect();
        let earlier = known.iter().map(|(turn, _)| *turn).filter(|turn| *turn < begin);
        for turn in earlier.chain(begin..=end) {
            let at = |minute: i64| (turn * period + minute) as f64;
            let planned = scale.trace(calls.iter().map(|call| (call.station, at(call.arrival), at(call.departure))));
            let stops = known.iter().find(|(own, _)| *own == turn).map_or(&[][..], |(_, stops)| *stops);
            let real = real_way(fleet, scale, timetable, turn, stops, now);
            if [&planned, &real].into_iter().flatten().any(|piece| is_seen(piece, scale.plot)) {
                courses.push(Course { timetable, turn, kind, planned, real });
            }
        }
    }
    courses
}

fn is_seen(piece: &[Pos2], plot: Rect) -> bool {
    piece[0].x < plot.max.x && piece[piece.len() - 1].x > plot.min.x
}

/// Where a train has been, up to where it is now.
fn real_way(
    fleet: &Fleet,
    scale: &Scale,
    timetable: &Timetable,
    turn: i64,
    stops: &[PassedStop],
    now: f64,
) -> Vec<Vec<Pos2>> {
    let minutes = |seconds: i64| seconds as f64 / 60.0;
    let is_last = |stop: &PassedStop| stop.call + 1 >= timetable.turn().len();
    let running = fleet.trains_of(timetable.id).find(|train| train.run().is_some_and(|run| run.turn == turn));
    let mut pieces = scale.trace(stops.iter().map(|stop| {
        let arrived = minutes(stop.arrived);
        let left = match stop.left {
            Some(left) => minutes(left),
            None if running.is_some() && !is_last(stop) => now,
            None => arrived,
        };
        // It may have come there hours before it began.
        (stop.station, if stop.call == 0 { left } else { arrived }, left)
    }));
    let on_way = running.and_then(|train| Some((train, stops.last()?, train.run()?)));
    if let Some((train, last, run)) = on_way
        && let Some(left) = last.left
        && let Some(next) = timetable.turn().get(run.call)
        && let (Some(from), Some(to)) = (scale.y(last.station), scale.y(next.station))
    {
        let (start, here) = (pos2(scale.x(minutes(left)), from), scale.x(now));
        let here = pos2(here, from + (to - from) * share_of_way(fleet, train, last.station, next.station));
        match pieces.last_mut().filter(|piece| piece.last() == Some(&start)) {
            Some(piece) => piece.push(here),
            None => pieces.push(vec![start, here]),
        }
    }
    pieces
}

/// How much of the way from one station to another a train has behind it, by how far it is from both.
fn share_of_way(fleet: &Fleet, train: &Train, from: i32, to: i32) -> f32 {
    let network = fleet.network();
    let places = [from, to].map(|id| fleet.control().station(id).map(|station| station.middle(network)));
    let [Some(from), Some(to)] = places else { return 0.5 };
    let stances = fleet.stances_of(train);
    let middle = stances[stances.len() / 2].middle();
    let (gone, left) = (middle.distance(from), middle.distance(to));
    gone / (gone + left).max(1.0)
}

/// Writes the numbers of trains along their lines, where there is room for them.
fn write_numbers(
    painter: &bevy_egui::egui::Painter,
    fleet: &Fleet,
    scale: &Scale,
    courses: &[Course],
    first: Option<usize>,
) {
    let mut taken: Vec<Pos2> = Vec::new();
    let rest = (0..courses.len()).filter(|i| Some(*i) != first);
    for i in first.into_iter().chain(rest) {
        let course = &courses[i];
        let name = fleet.name_of_timetable(course.timetable);
        let galley = painter.layout_no_wrap(name, small_font(), IVORY);
        let (width, height) = (galley.size().x, galley.size().y);
        // The longest stretch of it between two stations that is to be seen.
        let stretches = course.planned.iter().flat_map(|piece| piece.windows(2));
        let seen = stretches.filter_map(|pair| within(pair[0], pair[1], scale.plot));
        let mut seen: Vec<(Pos2, Pos2)> = seen.filter(|(a, b)| a.distance(*b) > width + 10.0 && a.y != b.y).collect();
        seen.sort_by(|a, b| b.0.distance(b.1).total_cmp(&a.0.distance(a.1)));
        for (a, b) in seen {
            let along = (b - a).normalized();
            // On its upper side, whichever way it goes.
            let up = vec2(along.y, -along.x);
            let begin = a + (b - a) / 2.0 - along * width / 2.0 + up * (height + 1.0);
            let middle = begin + along * width / 2.0 - up * height / 2.0;
            let own = [-0.5, -0.25, 0.0, 0.25, 0.5].map(|share| middle + along * width * share);
            let is_inside = own.iter().all(|own| scale.plot.shrink(height / 2.0).contains(*own));
            if !is_inside || own.iter().any(|own| taken.iter().any(|other| own.distance(*other) < BETWEEN_NUMBERS)) {
                continue;
            }
            taken.extend(own);
            // Other lines are fainter behind it.
            let (right, down) = (along * width, -up * height);
            let corners = vec![begin, begin + right, begin + right + down, begin + down];
            painter.add(Shape::convex_polygon(corners, GROUND.gamma_multiply(0.7), Stroke::NONE));
            painter.add(TextShape::new(begin, galley, IVORY).with_angle(along.angle()));
            break;
        }
    }
}

/// The part of a stretch between the left and the right edge.
fn within(a: Pos2, b: Pos2, plot: Rect) -> Option<(Pos2, Pos2)> {
    if b.x <= plot.min.x || a.x >= plot.max.x {
        return None;
    }
    let at = |x: f32| if b.x > a.x { a + (b - a) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) } else { a };
    Some((if a.x < plot.min.x { at(plot.min.x) } else { a }, if b.x > plot.max.x { at(plot.max.x) } else { b }))
}

/// Its name, where it goes and how late it is or was.
fn describe(fleet: &Fleet, course: &Course) -> String {
    let timetable = course.timetable;
    let calls = timetable.turn();
    let name = |station: i32| fleet.station_named(station).unwrap_or("Zrušená stanice");
    let (first, last) = (calls[0], calls[calls.len() - 1]);
    let mut text = format!(
        "{}  {} {} – {} {}",
        fleet.name_of_timetable(timetable),
        show_minute(first.departure + course.turn * timetable.period()),
        name(first.station),
        name(last.station),
        show_minute(last.arrival + course.turn * timetable.period()),
    );
    let running = fleet.trains_of(timetable.id).find(|train| train.run().is_some_and(|run| run.turn == course.turn));
    let late = running.and_then(|train| fleet.delay_of(train)).or_else(|| {
        let stops = fleet.passages_of(timetable.id).find(|(turn, _)| *turn == course.turn)?.1;
        let last = stops.last().filter(|stop| stop.call > 0)?;
        Some(last.arrived - (course.turn * timetable.period() + calls.get(last.call)?.arrival) * 60)
    });
    if let Some(late) = late {
        text += &match late / 60 {
            ..=0 => "\nVčas".to_owned(),
            minutes => format!("\nZpoždění {minutes} min"),
        };
    }
    text
}

fn distance_to(mouse: Pos2, piece: &[Pos2]) -> f32 {
    let to = |pair: &[Pos2]| {
        let way = pair[1] - pair[0];
        let share =
            if way.length_sq() > 0.0 { ((mouse - pair[0]).dot(way) / way.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
        mouse.distance(pair[0] + way * share)
    };
    piece.windows(2).map(to).fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> Scale {
        let line = ServedLine { stations: vec![(1, 0.0), (2, 1000.0), (3, 4000.0)], trains: 1 };
        Scale::new(Rect::from_min_size(pos2(100.0, 50.0), vec2(600.0, 332.0)), &line, 360.0, 60.0)
    }

    #[test]
    fn stations_are_as_far_apart_as_on_the_track() {
        let scale = scale();
        assert_eq!((scale.y(1), scale.y(3), scale.y(4)), (Some(66.0), Some(366.0), None));
        let y = scale.y(2).unwrap();
        assert!((141.0..=167.0).contains(&y), "a quarter of the way, or a little more: {y}");
        assert_eq!((scale.x(360.0), scale.x(420.0)), (100.0, 700.0));
        assert!((scale.minute_at(400.0) - 390.0).abs() < 0.001);
    }

    #[test]
    fn a_way_is_only_drawn_on_its_line() {
        let scale = scale();
        let pieces = scale.trace([(9, 360.0, 360.0), (1, 365.0, 367.0), (2, 370.0, 370.0), (9, 380.0, 380.0)]);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].iter().map(|at| at.x).collect::<Vec<_>>(), [150.0, 170.0, 200.0]);
        assert!(scale.trace([(9, 360.0, 360.0), (1, 365.0, 365.0), (9, 370.0, 370.0)]).is_empty());
    }

    #[test]
    fn only_what_is_seen_of_a_stretch_counts() {
        let plot = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let seen = within(pos2(-50.0, 0.0), pos2(150.0, 100.0), plot);
        assert_eq!(seen, Some((pos2(0.0, 25.0), pos2(100.0, 75.0))));
        assert_eq!(within(pos2(-50.0, 0.0), pos2(-10.0, 100.0), plot), None);
    }
}
