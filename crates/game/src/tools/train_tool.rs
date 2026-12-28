//! Puts trains on the track and tells them where to go.

use super::demolition::SIGNAL_PICK;
use super::glow::Glow;
use super::mode::TrackMode;
use super::options::Options;
use super::scene::{Ghost, Preview, Scene, TRAIN_PICK};
use super::signal_tool::find_end;
use sim::math::{Vec2, direction};
use sim::tracks::{TrackCurve, TrackNetwork, TrackPosition, TrackTravel};
use sim::trains::{Destination, Fleet, NextPlan, Train, TripKind, TripPlan};

#[derive(Debug, Default)]
pub struct TrainTool {
    is_turned: bool,
}

impl TrainTool {
    pub fn turn(&mut self) {
        self.is_turned = !self.is_turned;
    }

    /// Keeps facing the same way on the map whichever way the track was laid.
    fn is_facing_forward(&self, network: &TrackNetwork, place: TrackPosition) -> bool {
        let way = direction(network.heading_at(place));
        let is_east = if way.x.abs() > 0.01 { way.x > 0.0 } else { way.y > 0.0 };
        is_east != self.is_turned
    }

    /// Returns the new train's number, or none if there is no room for it.
    pub fn place(&self, fleet: &mut Fleet, scene: &Scene, options: &Options) -> Option<i32> {
        let place = fleet.network().find(scene.ground(), scene.pick_range())?;
        let is_forward = self.is_facing_forward(fleet.network(), place);
        let id = fleet.place(place, is_forward, &options.vehicles()).ok()?;
        let numbers: Vec<i32> = fleet.train(id).cars().iter().map(|car| car.id).collect();
        for (number, _) in numbers.into_iter().zip(&options.cars).filter(|(_, planned)| planned.is_loaded) {
            // It has only just been put there, so it stands.
            let _ = fleet.set_loaded(id, Some(number), true);
        }
        Some(id)
    }

    pub fn preview_placing(&self, fleet: &Fleet, scene: &Scene, options: &Options, preview: &mut Preview) -> String {
        let (network, vehicles) = (fleet.network(), &options.vehicles());
        if let Some(standing) = fleet.find(scene.ground(), TRAIN_PICK) {
            return format!("{}. Klepnutím vybereš", fleet.name_of(standing));
        }
        let Some(place) = network.find(scene.ground(), scene.pick_range()) else {
            return "Klepni na kolej, kam chceš vlak postavit".into();
        };
        if let Some(problem) = fleet.find_problem(place, vehicles) {
            return problem.into();
        }
        if let Some(stances) = fleet.stances_at(place, self.is_facing_forward(network, place), vehicles) {
            let cars = options.cars.iter().zip(stances).map(|(car, stance)| {
                let wire = network.segment(stance.segment_id).equipment.catenary;
                (*car, stance, car.vehicle.supplies.contains(&wire))
            });
            preview.ghost = Some(Ghost::Train(cars.collect()));
        }
        match fleet.find_missing_supply(place, vehicles) {
            Some(supply) => {
                format!("Klepnutím postavíš, {{R}} otočí. Bez proudu nepojede, potřebuje trolej {supply}")
            }
            None => "Klepnutím postavíš, {R} otočí".into(),
        }
    }
}

/// Sends a train to where the mouse is, or tells it to go there after all else if `adds` is set. Returns its trip.
pub fn send(fleet: &mut Fleet, id: i32, mode: TrackMode, scene: &Scene, adds: bool) -> Option<TripPlan> {
    let next = plan_to(fleet, fleet.train(id), mode, scene, adds).filter(|next| next.plan.is_valid())?;
    let is_sent = if adds {
        fleet.send_next(id, &next)
    } else {
        fleet.send_as(id, &next.plan.destination, next.plan.kind).is_valid()
    };
    is_sent.then_some(next.plan)
}

/// `adds` tells whether the train has got a point with this tool, so that another one would come after it.
pub fn preview_destination(
    fleet: &Fleet,
    id: i32,
    mode: TrackMode,
    scene: &Scene,
    adds: bool,
    preview: &mut Preview,
) -> String {
    let train = fleet.train(id);
    let Some(NextPlan { before, moves_on, plan }) = plan_to(fleet, train, mode, scene, adds) else {
        let hint = if mode == TrackMode::Couple {
            "Klepni na stojící vozy"
        } else {
            "Klepni na kolej, návěstidlo nebo nástupiště, kde má vlak zastavit"
        };
        return hint.into();
    };
    if let Some(problem) = plan.problem {
        return problem;
    }

    for plan in before.iter().chain([&plan]) {
        mark_way(fleet, train, plan, preview);
    }
    // Its trip and the points after it.
    let points = train.trip().filter(|trip| !trip.is_cancelled).map_or(0, |_| 1 + train.orders().len());
    let is_further = adds && points > 0;
    if is_further {
        // The end of its trip has no number of its own while nothing comes after it.
        let trip = train.trip().filter(|_| train.orders().is_empty());
        let trip = trip.map(|trip| before.as_ref().map_or((&trip.path, trip.stop), |plan| (&plan.path, plan.stop)));
        let ends = trip.map(|end| (1, end)).into_iter().chain([(points + 1, (&plan.path, plan.stop))]);
        preview.points = ends.map(|(number, (path, stop))| (number, end_of(fleet.network(), path, stop))).collect();
    }

    let (length, turn) = (distance(plan.length), if plan.reverses { ", vlak změní směr" } else { "" });
    if let Some(target) = plan.destination.couple_to {
        let target = fleet.name_of(fleet.train(target));
        return if is_further {
            format!("Bod {}, {length}{turn}. Klepnutím přidáš, že má zapřáhnout {target}", points + 1)
        } else {
            format!("{length}{turn}. Klepnutím dojede a zapřáhne {target}")
        };
    }
    let place = plan.destination.platform_number.map_or_else(String::new, |number| {
        let station = plan.destination.station_id.and_then(|id| fleet.network().stations().get(&id));
        let station = station.map_or_else(String::new, |station| format!("{}, ", station.name));
        format!(", {station}nástupiště {number}")
    });
    let place = if place.is_empty() { name_of_end(fleet, &plan) } else { place };
    let clears = match before {
        Some(_) => format!(". Předtím popojede o {} dál, aby uvolnil výhybku", distance(moves_on.max(10.0))),
        None => String::new(),
    };
    // What Shift would change.
    let other = match plan.kind {
        _ if scene.is_shift => "",
        TripKind::Train => ", se Shiftem na posun",
        TripKind::Shunting => ", se Shiftem pojede jako vlak",
    };
    let way = format!("{length}{place}{turn}{clears}");
    match plan.kind {
        TripKind::Train if is_further => format!("Bod {}, jako vlak, {way}. Klepnutím přidáš{other}", points + 1),
        TripKind::Shunting if is_further => format!("Bod {}, posun, {way}. Klepnutím přidáš{other}", points + 1),
        TripKind::Train => format!("{way}. Klepnutím vlak vypravíš{other}"),
        TripKind::Shunting => format!("Posun, {way}. Klepnutím vyrazí{other}"),
    }
}

/// Where a way ends.
pub fn end_of(network: &TrackNetwork, path: &[TrackTravel], stop: f32) -> Vec2 {
    let last = path.last().expect("a way has segments");
    let curve = network.curve(last.segment_id);
    curve.point_at(last.along(curve.length, stop))
}

/// Shows a way, and wider where the train will stand.
fn mark_way(fleet: &Fleet, train: &Train, plan: &TripPlan, preview: &mut Preview) {
    preview.ribbon(way_back(fleet.network(), plan, plan.length), Glow::Good, 1.6, 0.6);
    preview.ribbon(way_back(fleet.network(), plan, train.length()), Glow::Standing, 3.2, 0.58);
}

/// The last metres of a way, back from where it stops.
pub fn way_back(network: &TrackNetwork, plan: &TripPlan, metres: f32) -> Vec<TrackCurve> {
    let (mut to, mut left) = (plan.stop, plan.length.min(metres));
    let mut ways = Vec::new();
    for (i, travel) in plan.path.iter().enumerate().rev() {
        if left <= 0.0 {
            break;
        }
        let from = (to - left).max(0.0);
        ways.extend(cut(network, *travel, from, to));
        left -= to - from;
        if i > 0 {
            to = network.length_of(plan.path[i - 1]);
        }
    }
    ways
}

/// The signal or the track where a trip ends, for use inside a sentence.
fn name_of_end(fleet: &Fleet, plan: &TripPlan) -> String {
    let (names, last) = (fleet.control().names(), plan.path.last());
    let signal = last.filter(|_| plan.destination.node_id.is_some());
    let signal = signal.and_then(|last| fleet.network().signal_at_end(*last)).and_then(|end| names.signal(end.id));
    let track = last.and_then(|last| names.track(last.segment_id));
    match (signal, track) {
        (Some(signal), _) => format!(" k {signal}"),
        (None, Some(track)) => format!(" na kolej {track}"),
        (None, None) => String::new(),
    }
}

/// A trip to the vehicles under the mouse, to a signal, track end or platform near it, or else to the
/// nearest place on the track.
fn plan_to(fleet: &Fleet, train: &Train, mode: TrackMode, scene: &Scene, adds: bool) -> Option<NextPlan> {
    let (network, ground) = (fleet.network(), scene.ground());
    if let Some(other) = fleet.find(ground, TRAIN_PICK)
        && (other.id() != train.id() || mode == TrackMode::Couple)
    {
        let (id, other) = (train.id(), other.id());
        return Some(if adds { fleet.plan_next_coupling(id, other) } else { fleet.plan_coupling(id, other).into() });
    }
    if mode == TrackMode::Couple {
        return None;
    }
    let range = scene.pick_range();
    let place = network.find(ground, range);
    let is_on_platform = network.platforms().values().any(|platform| platform.has(ground));
    let joint = find_end(network, ground, if is_on_platform { SIGNAL_PICK } else { range });
    let destinations = [
        joint.map(Destination::joint),
        Destination::at_platform(network, ground, place, train.length()),
        place.map(|place| Destination::on_track(network, place)),
    ];

    let plan_as = |destination: &Destination, kind: Option<TripKind>| match kind {
        _ if adds => fleet.plan_next(train.id(), destination, kind),
        Some(kind) => fleet.plan_trip_as(train.id(), destination, kind).into(),
        None => fleet.plan_trip(train.id(), destination).into(),
    };
    let mut first: Option<NextPlan> = None;
    for destination in destinations.iter().flatten() {
        let mut next = plan_as(destination, None);
        if scene.is_shift && !next.plan.path.is_empty() {
            next = plan_as(destination, Some(next.plan.kind.other()));
        }
        // A signal may be for the other direction only, then the train can still stop there.
        if !next.plan.path.is_empty() {
            return Some(next);
        }
        if first.is_none() || next.plan.lacks_power {
            first = Some(next);
        }
    }
    first
}

/// A part of a segment, in metres in the direction of travel. None if nothing is left of it.
pub fn cut(network: &TrackNetwork, travel: TrackTravel, from: f32, to: f32) -> Option<TrackCurve> {
    let curve = network.curve(travel.segment_id);
    let (from, to) = (from.max(0.0), to.min(curve.length));
    if to - from < 0.1 {
        return None;
    }
    Some(if travel.forward { curve.slice(from, to) } else { curve.slice(curve.length - to, curve.length - from) })
}

/// The way distances are told to the player.
pub fn distance(metres: f32) -> String {
    if metres < 1000.0 {
        format!("{:.0} m", (metres / 10.0).round() * 10.0)
    } else {
        format!("{:.1} km", metres / 1000.0).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_rounded() {
        assert_eq!(distance(4.0), "0 m");
        assert_eq!(distance(123.0), "120 m");
        assert_eq!(distance(1250.0), "1,2 km");
    }
}
