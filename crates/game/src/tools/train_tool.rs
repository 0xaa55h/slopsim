//! Puts trains on the track and tells them where to go.

use super::demolition::SIGNAL_PICK;
use super::glow::Glow;
use super::mode::TrackMode;
use super::options::Options;
use super::scene::{Ghost, Preview, Scene, TRAIN_PICK};
use super::signal_tool::find_end;
use sim::math::direction;
use sim::tracks::{TrackCurve, TrackNetwork, TrackPosition, TrackTravel};
use sim::trains::{Destination, Fleet, Train, TripKind, TripPlan};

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
        fleet.place(place, is_forward, &options.vehicles).ok()
    }

    pub fn preview_placing(&self, fleet: &Fleet, scene: &Scene, options: &Options, preview: &mut Preview) -> String {
        let (network, vehicles) = (fleet.network(), &options.vehicles);
        if let Some(standing) = fleet.find(scene.ground(), TRAIN_PICK) {
            return format!("{}. Klepnutím vybereš", standing.name());
        }
        let Some(place) = network.find(scene.ground(), scene.pick_range()) else {
            return "Klepni na kolej, kam chceš vlak postavit".into();
        };
        if let Some(problem) = fleet.find_problem(place, vehicles) {
            return problem.into();
        }
        if let Some(stances) = fleet.stances_at(place, self.is_facing_forward(network, place), vehicles) {
            let vehicles = vehicles.iter().zip(stances).map(|(vehicle, stance)| {
                let wire = network.segment(stance.segment_id).equipment.catenary;
                (*vehicle, stance, vehicle.supplies.contains(&wire))
            });
            preview.ghost = Some(Ghost::Train(vehicles.collect()));
        }
        match fleet.find_missing_supply(place, vehicles) {
            Some(supply) => {
                format!("Klepnutím postavíš, {{R}} otočí. Bez proudu nepojede, potřebuje trolej {supply}")
            }
            None => "Klepnutím postavíš, {R} otočí".into(),
        }
    }
}

/// True if the train is on its way.
pub fn send(fleet: &mut Fleet, id: i32, mode: TrackMode, scene: &Scene) -> bool {
    match plan_to(fleet, fleet.train(id), mode, scene) {
        Some(plan) if plan.is_valid() => fleet.send_as(id, &plan.destination, plan.kind).is_valid(),
        _ => false,
    }
}

pub fn preview_destination(fleet: &Fleet, id: i32, mode: TrackMode, scene: &Scene, preview: &mut Preview) -> String {
    let (network, train) = (fleet.network(), fleet.train(id));
    let Some(plan) = plan_to(fleet, train, mode, scene) else {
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

    // Back from where it stops: the way, and wider where the train will stand.
    let (mut to, mut left) = (plan.stop, plan.length);
    let (mut ways, mut stands) = (Vec::new(), Vec::new());
    for (i, travel) in plan.path.iter().enumerate().rev() {
        if left <= 0.0 {
            break;
        }
        let from = (to - left).max(0.0);
        let tail = to - (train.length() - (plan.length - left));
        ways.extend(cut(network, *travel, from, to));
        stands.extend(cut(network, *travel, from.max(tail), to));
        left -= to - from;
        if i > 0 {
            to = network.length_of(plan.path[i - 1]);
        }
    }
    preview.ribbon(ways, Glow::Good, 1.6, 0.6);
    preview.ribbon(stands, Glow::Standing, 3.2, 0.58);

    let (length, turn) = (distance(plan.length), if plan.reverses { ", vlak změní směr" } else { "" });
    if let Some(target) = plan.destination.couple_to {
        return format!("{length}{turn}. Klepnutím dojede a zapřáhne {}", fleet.train(target).name());
    }
    let place = plan.destination.platform_number.map_or_else(String::new, |number| {
        let station = plan.destination.station_id.and_then(|id| network.stations().get(&id));
        let station = station.map_or_else(String::new, |station| format!("{}, ", station.name));
        format!(", {station}nástupiště {number}")
    });
    let place = if place.is_empty() { name_of_end(fleet, &plan) } else { place };
    let other = |hint| if scene.is_shift { "" } else { hint };
    match plan.kind {
        TripKind::Train => format!("{length}{place}{turn}. Klepnutím vlak vypravíš{}", other(", se Shiftem na posun")),
        TripKind::Shunting => {
            format!("Posun, {length}{place}{turn}. Klepnutím vyrazí{}", other(", se Shiftem pojede jako vlak"))
        }
    }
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
fn plan_to(fleet: &Fleet, train: &Train, mode: TrackMode, scene: &Scene) -> Option<TripPlan> {
    let (network, ground) = (fleet.network(), scene.ground());
    if let Some(other) = fleet.find(ground, TRAIN_PICK)
        && (other.id() != train.id() || mode == TrackMode::Couple)
    {
        return Some(fleet.plan_coupling(train.id(), other.id()));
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

    let mut first: Option<TripPlan> = None;
    for destination in destinations.iter().flatten() {
        let mut plan = fleet.plan_trip(train.id(), destination);
        if scene.is_shift && !plan.path.is_empty() {
            plan = fleet.plan_trip_as(train.id(), destination, plan.kind.other());
        }
        // A signal may be for the other direction only, then the train can still stop there.
        if !plan.path.is_empty() {
            return Some(plan);
        }
        if first.is_none() || plan.lacks_power {
            first = Some(plan);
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
