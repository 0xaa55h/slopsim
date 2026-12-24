//! The station most tests take place in, and what they do with trains.

use sim::math::{Vec2, max_by_key, min_by_key, normalized, vec2};
use sim::signals::{RoutePlan, SignalType, TrackSignal};
use sim::tracks::{TrackAnchor, TrackEquipment, TrackNetwork, TrackPosition, planner};
use sim::trains::{BPEE, Destination, ESO_ORIGINAL, Fleet, Train, Vehicle, VehicleType};
use std::f32::consts::PI;
use std::ops::{Deref, DerefMut};

pub const EAST: f32 = 0.0;
pub const WEST: f32 = PI;
pub const TICK: f32 = 1.0 / 30.0;

// Most of these tracks have no wire, as that matters only to the tests of power.
pub static ESO: VehicleType = VehicleType { supplies: &[], ..ESO_ORIGINAL };
pub static WAGON: VehicleType = VehicleType { top_speed: 120, ..BPEE };

/// Station with a main track and a loop on the +Z side, then open line east with two block signals.
pub struct Station {
    fleet: Fleet,
    pub entry: TrackSignal,
    pub exit_main: TrackSignal,
    pub exit_loop: TrackSignal,
    pub block1: TrackSignal,
    pub block2: TrackSignal,
    pub far_entry: TrackSignal,
    pub far_exit: TrackSignal,
}

impl Deref for Station {
    type Target = Fleet;

    fn deref(&self) -> &Fleet {
        &self.fleet
    }
}

impl DerefMut for Station {
    fn deref_mut(&mut self) -> &mut Fleet {
        &mut self.fleet
    }
}

impl Station {
    pub fn new() -> Self {
        let mut fleet = Fleet::default();
        for (from, to) in [
            ((-1000.0, 0.0), (1500.0, 0.0)),
            ((-400.0, 0.0), (-320.0, 15.0)),
            ((400.0, 0.0), (320.0, 15.0)),
            ((-320.0, 15.0), (320.0, 15.0)),
        ] {
            fleet.edit(|n| lay(n, from.into(), to.into()));
        }
        let mut place = |x, z, heading, kind| signal(&mut fleet, vec2(x, z), heading, kind);
        let entry = place(-600.0, 0.0, EAST, SignalType::Entry);
        let exit_main = place(250.0, 0.0, EAST, SignalType::Exit);
        let near =
            fleet.network().segments().values().map(|s| s.curve).filter(|c| c.may_be_within(vec2(200.0, 25.0), 30.0));
        let on_loop = max_by_key(near.map(|c| c.point_at(c.closest_distance(vec2(200.0, 60.0)))), |p| p.y)
            .expect("there is a loop");
        let mut place = |x, z, heading, kind| signal(&mut fleet, vec2(x, z), heading, kind);
        Self {
            entry,
            exit_main,
            exit_loop: place(on_loop.x, on_loop.y, EAST, SignalType::Exit),
            block1: place(700.0, 0.0, EAST, SignalType::Block),
            block2: place(1000.0, 0.0, EAST, SignalType::Block),
            far_entry: place(1300.0, 0.0, EAST, SignalType::Entry),
            far_exit: place(1400.0, 0.0, WEST, SignalType::Exit),
            fleet,
        }
    }

    pub fn lay(&mut self, x1: f32, z1: f32, x2: f32, z2: f32) {
        self.edit(|n| lay(n, vec2(x1, z1), vec2(x2, z2)));
    }

    pub fn signal(&mut self, x: f32, z: f32, heading: f32, kind: SignalType) -> TrackSignal {
        signal(&mut self.fleet, vec2(x, z), heading, kind)
    }

    pub fn board(&mut self, x: f32, z: f32, speed: i32) -> TrackSignal {
        self.edit(|n| n.place_signal(&n.anchor_at(vec2(x, z), 1.0), EAST, SignalType::SpeedBoard, speed, false))
    }

    pub fn change(&mut self, signal: TrackSignal, kind: SignalType, speed: i32) {
        self.edit(|n| n.change_signal(signal.id, kind, speed, false));
    }

    /// The signal as it is now.
    pub fn now(&self, signal: TrackSignal) -> TrackSignal {
        self.network().signals()[&signal.id]
    }

    pub fn at(&self, x: f32, z: f32) -> TrackPosition {
        at(self.network(), x, z)
    }

    pub fn segment_at(&self, x: f32) -> i32 {
        self.at(x, 0.0).segment_id
    }

    /// On the track beside the main one, some metres before its exit signal.
    pub fn on_loop(&self, before: f32) -> TrackPosition {
        let exit = self.network().nodes()[&self.exit_loop.node_id].position;
        self.network().find(exit - vec2(before, 0.0), 25.0).expect("there is a loop")
    }

    pub fn set(&mut self, from: TrackSignal, to: TrackSignal) -> RoutePlan {
        self.control_mut().set_route(from.id, to.node_id, false)
    }

    pub fn shows(&self, signal: TrackSignal) -> String {
        self.control().aspect_of(&signal).describe()
    }

    pub fn occupy(&mut self, segment_id: i32, occupied: bool) {
        self.control_mut().set_occupied(segment_id, occupied);
    }

    pub fn put(&mut self, x: f32, east: bool, vehicles: &[Vehicle]) -> i32 {
        let place = self.at(x, 0.0);
        put(&mut self.fleet, place, east, vehicles)
    }

    /// The joint nearest to a place on the main track.
    pub fn node_at(&self, x: f32) -> i32 {
        min_by_key(self.network().nodes().values(), |n| n.position.distance(vec2(x, 0.0))).expect("there are joints").id
    }

    pub fn spot(&self, x: f32) -> Destination {
        Destination::on_track(self.network(), self.at(x, 0.0))
    }
}

/// Lays a track that has to be possible.
pub fn lay(network: &mut TrackNetwork, from: Vec2, to: Vec2) {
    let problem = try_to_lay(network, from, to, TrackEquipment::default());
    assert_eq!(problem, None, "test track from {from} to {to}");
}

/// Lays a track if it is possible, or tells why it is not.
pub fn try_to_lay(network: &mut TrackNetwork, from: Vec2, to: Vec2, equipment: TrackEquipment) -> Option<String> {
    let (start, end) = (network.anchor_at(from, 1.0), network.anchor_at(to, 1.0));
    let plan = planner::plan(network, &start, &end, true);
    if plan.is_valid() {
        network.build(start, end, plan.curves, equipment);
    }
    plan.problem
}

/// Lays straight pieces one after another from the origin to the east.
pub fn line(parts: &[(f32, TrackEquipment)]) -> TrackNetwork {
    let mut network = TrackNetwork::new();
    let mut from = 0.0;
    for (length, equipment) in parts {
        let curve = sim::tracks::TrackCurve::new(vec2(from, 0.0), 0.0, *length, 0.0);
        network.build(network.anchor_at(curve.start, 0.1), TrackAnchor::free(curve.end()), vec![curve], *equipment);
        from += length;
    }
    network
}

fn signal(fleet: &mut Fleet, place: Vec2, heading: f32, kind: SignalType) -> TrackSignal {
    fleet.edit(|n| n.place_signal(&n.anchor_at(place, 1.0), heading, kind, 0, false))
}

pub fn at(network: &TrackNetwork, x: f32, z: f32) -> TrackPosition {
    network.find(vec2(x, z), 1.0).unwrap_or_else(|| panic!("there is no track at {x}, {z}"))
}

pub fn put(fleet: &mut Fleet, place: TrackPosition, east: bool, vehicles: &[Vehicle]) -> i32 {
    let is_along = fleet.network().heading_at(place).cos() > 0.0;
    fleet.place(place, is_along == east, vehicles).expect("there is room for the train")
}

/// The leading end.
pub fn nose(fleet: &Fleet, id: i32) -> Vec2 {
    let train = fleet.train(id);
    let stances = fleet.stances_of(train);
    let (index, sign) = if train.is_reversed() { (stances.len() - 1, -1.0) } else { (0, 1.0) };
    let ahead = normalized(stances[index].front - stances[index].rear) * sign;
    stances[index].middle() + ahead * train.cars()[index].vehicle.length / 2.0
}

/// Lets time pass until the condition holds. False if it does not within so many seconds.
pub fn wait(fleet: &mut Fleet, seconds: f32, mut until: impl FnMut(&Fleet) -> bool) -> bool {
    let mut time = 0.0;
    while time < seconds {
        if until(fleet) {
            return true;
        }
        fleet.advance(TICK);
        time += TICK;
    }
    until(fleet)
}

/// Lets time pass until the train's trip ends, and looks after every moment.
pub fn follow(fleet: &mut Fleet, id: i32, seconds: f32, mut look: impl FnMut(&Fleet)) -> bool {
    wait(fleet, seconds, |fleet| {
        look(fleet);
        is_done(fleet, id)
    })
}

pub fn arrive(fleet: &mut Fleet, id: i32, seconds: f32) -> bool {
    follow(fleet, id, seconds, |_| ())
}

pub fn is_done(fleet: &Fleet, id: i32) -> bool {
    fleet.train(id).trip().is_none()
}

pub fn pass_time(fleet: &mut Fleet, seconds: f32) {
    wait(fleet, seconds, |_| false);
}

/// In km/h.
pub fn speed(train: &Train) -> f32 {
    train.speed() * 3.6
}

/// Why the train waits.
pub fn problem(fleet: &Fleet, id: i32) -> Option<&str> {
    fleet.train(id).trip()?.problem.as_deref()
}
