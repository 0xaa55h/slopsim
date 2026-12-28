use super::{Destination, Order, Run, Vehicle, VehicleKind};
use crate::math::{Vec2, sum};
use crate::signals::{RouteId, slower};
use crate::tracks::TrackTravel;
use serde::{Deserialize, Serialize};

// In km/h.
const SHUNTING_SPEED: i32 = 40;
const PUSHING_SPEED: i32 = 30;
/// With it, trains with freight wagons can stop within the 1000 m that signals count on.
const FREIGHT_SPEED: i32 = 100;

/// Track under a train, and the speed in km/h allowed there when it came; 0 means no restriction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrainStep {
    pub travel: TrackTravel,
    #[serde(default)]
    pub limit: i32,
}

/// A speed in km/h that holds until the whole train has passed a place, metres ahead of its leading end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SwitchLimit {
    pub speed: i32,
    pub end: f32,
}

/// How a train goes to its destination (SŽ D1, article 6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TripKind {
    #[default]
    Train,
    /// Within the station of its destination. Up to there it is a train (article 238).
    Shunting,
}

impl TripKind {
    pub fn other(self) -> Self {
        match self {
            Self::Train => Self::Shunting,
            Self::Shunting => Self::Train,
        }
    }
}

/// A way for a train to a destination, or why it cannot go there.
#[derive(Clone, Debug, PartialEq)]
pub struct TripPlan {
    pub destination: Destination,
    pub kind: TripKind,
    /// Starts with the segment under the leading end. Empty if there is no way.
    pub path: Vec<TrackTravel>,
    /// Metres along the last segment to where the leading end stops.
    pub stop: f32,
    /// The train has to change direction first.
    pub reverses: bool,
    /// Metres to go.
    pub length: f32,
    pub problem: Option<String>,
    /// There would be a way if only the train had power all along it.
    pub lacks_power: bool,
}

impl TripPlan {
    pub fn is_valid(&self) -> bool {
        self.problem.is_none()
    }

    /// Whether the train stands at the destination already.
    pub(super) fn is_there(&self) -> bool {
        self.path.len() == 1 && self.destination.couple_to.is_none() && self.length < 0.5
    }

    pub(super) fn refused(destination: Destination, problem: String) -> Self {
        Self {
            destination,
            kind: TripKind::Train,
            path: Vec::new(),
            stop: 0.0,
            reverses: false,
            length: 0.0,
            problem: Some(problem),
            lacks_power: false,
        }
    }
}

/// One vehicle on the map. Keeps its number whichever train it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub id: i32,
    pub vehicle: Vehicle,
    /// It faces the end of the train instead of its first vehicle.
    pub is_turned: bool,
    /// It carries the load of its type.
    pub is_loaded: bool,
}

impl Car {
    /// Empty, facing ahead, and without a number yet.
    pub fn new(vehicle: Vehicle) -> Self {
        Self { id: 0, vehicle, is_turned: false, is_loaded: false }
    }

    /// The same with a load, if it can carry one.
    pub fn loaded(vehicle: Vehicle) -> Self {
        Self { is_loaded: vehicle.load.is_some(), ..Self::new(vehicle) }
    }

    /// The name of its picture.
    pub fn picture(&self) -> String {
        format!("{}{}", self.vehicle.icon, if self.is_loaded { "_loaded" } else { "" })
    }

    /// In tonnes, with what it carries.
    pub fn mass(&self) -> f32 {
        let load = self.vehicle.load.filter(|_| self.is_loaded);
        self.vehicle.mass + load.map_or(0.0, |load| load.mass)
    }

    /// Whether it and the one behind it are cars of one unit, which cannot be parted.
    pub fn is_joined_to(&self, next: &Car) -> bool {
        let (own, other) = (self.vehicle, next.vehicle);
        let behind = if self.is_turned { own.is_joined_ahead } else { own.is_joined_behind };
        let ahead = if next.is_turned { other.is_joined_behind } else { other.is_joined_ahead };
        behind && ahead
    }
}

/// A train's journey to a destination.
#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    pub destination: Destination,
    pub kind: TripKind,
    /// It has come to the part of its way where it is shunting.
    pub is_shunting: bool,
    /// It has left a station and not come into another one yet, so it is no shunting there.
    pub(super) is_outside: bool,
    /// What is left of it, from the segment under the leading end.
    pub path: Vec<TrackTravel>,
    /// Metres along the last segment of the path to where the leading end stops.
    pub stop: f32,
    /// What the train is waiting for, if anything.
    pub problem: Option<String>,
    /// It waits only for a more important train.
    pub(super) gives_way: bool,
    /// The way to the first signal is locked, so the train may set off.
    pub is_started: bool,
    /// The train is braking, and the trip ends when it stands.
    pub is_cancelled: bool,
    /// The signal before taken track that could call the train on, if the player wishes.
    pub(super) may_call_on_at: Option<i32>,
    /// The signal at which the player has allowed that.
    pub(super) called_on_at: Option<i32>,
    pub(super) routes: Vec<RouteId>,
    pub(super) until_dispatch: f32,
}

impl Trip {
    pub(super) fn new(destination: Destination, kind: TripKind, path: Vec<TrackTravel>, stop: f32) -> Self {
        Self {
            destination,
            kind,
            is_shunting: false,
            is_outside: false,
            path,
            stop,
            problem: None,
            gives_way: false,
            is_started: false,
            is_cancelled: false,
            may_call_on_at: None,
            called_on_at: None,
            routes: Vec::new(),
            until_dispatch: 0.0,
        }
    }

    /// Whether the train waits only because the track beyond the signal is taken, so that the signal
    /// could call it on.
    pub fn may_call_on(&self) -> bool {
        !self.is_cancelled && self.may_call_on_at.is_some()
    }
}

/// Vehicles in a row. Only [`super::Fleet`] and its helpers move them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Train {
    pub(super) id: i32,
    pub(super) cars: Vec<Car>,
    // These follow from the cars.
    length: f32,
    top_speed: i32,
    mass: f32,
    power: f32,
    pull: f32,
    braking: f32,
    brake_delay: f32,

    pub(super) speed: f32,
    /// How much its brakes slow it down now, in m/s².
    pub(super) brakes: f32,
    pub(super) trip: Option<Trip>,
    /// Where it goes after that.
    pub(super) orders: Vec<Order>,
    /// The one the player has given it. Without it goes by its vehicles.
    pub(super) category: Option<i32>,
    /// How far it has got with its timetable, if it has one.
    pub(super) run: Option<Run>,
    /// A locomotive without a train of its own. It waits in a station for one that changes its locomotive.
    pub(super) is_spare: bool,
    pub(super) driven: f32,
    pub(super) driving_time: f32,
    pub(super) notice: Option<String>,
    pub(super) is_reversed: bool,
    pub(super) steps: Vec<TrainStep>,
    pub(super) front: f32,
    /// Where the leading end is, to find it again when its segment is replaced.
    pub(super) nose: Vec2,
    /// Speed given by the last speed board, in km/h; 0 if by none.
    pub(super) line_speed: i32,
    /// Speed the last main signal gives up to the next one; 0 if none.
    pub(super) section_speed: i32,
    /// The last main signal called it on: something may stand on the track ahead.
    pub(super) is_on_sight: bool,
    /// The next main signal may raise it once the driver sees it.
    pub(super) may_section_rise: bool,
    /// What main signals give for the switches just behind them.
    pub(super) switches: Vec<SwitchLimit>,
}

impl Train {
    pub(super) fn new(id: i32, cars: Vec<Car>) -> Self {
        let mut train = Self { id, ..Self::default() };
        train.set_cars(cars);
        train
    }

    pub(super) fn set_cars(&mut self, cars: Vec<Car>) {
        let total = |of: fn(&Car) -> f32| sum(cars.iter().map(of));
        self.length = total(|c| c.vehicle.length);
        self.mass = total(Car::mass);
        self.power = total(|c| c.vehicle.power);
        self.pull = total(|c| c.vehicle.pull);
        self.braking = total(|c| c.mass() * c.vehicle.braking()) / self.mass;
        self.brake_delay = total(|c| c.mass() * c.vehicle.brake_delay()) / self.mass;
        self.top_speed = cars.iter().map(|c| c.vehicle.top_speed).min().expect("a train has vehicles");
        if cars.iter().any(|c| c.vehicle.kind == VehicleKind::Freight) {
            self.top_speed = self.top_speed.min(FREIGHT_SPEED);
        }
        self.cars = cars;
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn name(&self) -> String {
        format!("{} {}", if self.is_powered() { "Vlak" } else { "Vozy" }, self.id)
    }

    /// In the order they were put together, whichever way the train is going.
    pub fn cars(&self) -> &[Car] {
        &self.cars
    }

    pub fn vehicles(&self) -> impl DoubleEndedIterator<Item = Vehicle> + ExactSizeIterator + '_ {
        self.cars.iter().map(|c| c.vehicle)
    }

    pub fn length(&self) -> f32 {
        self.length
    }

    /// In km/h.
    pub fn top_speed(&self) -> i32 {
        self.top_speed
    }

    pub fn mass(&self) -> f32 {
        self.mass
    }

    /// Of all locomotives, whether or not they have a wire they can use.
    pub fn power(&self) -> f32 {
        self.power
    }

    pub fn pull(&self) -> f32 {
        self.pull
    }

    /// How well its brakes slow it down, in m/s².
    pub fn braking(&self) -> f32 {
        self.braking
    }

    /// Seconds until its brakes bite fully.
    pub(super) fn brake_delay(&self) -> f32 {
        self.brake_delay
    }

    /// Seconds at its present speed that go by, as good as unbraked, before its brakes bite fully.
    pub(super) fn brake_lag(&self) -> f32 {
        let missing = 1.0 - (self.brakes / self.braking).min(1.0);
        self.brake_delay / 2.0 * missing * missing
    }

    /// Metres it takes to stop.
    pub(super) fn braking_distance(&self) -> f32 {
        self.speed * (self.speed / (2.0 * self.braking) + self.brake_lag())
    }

    /// Without a locomotive it only stands where it was left.
    pub fn is_powered(&self) -> bool {
        self.power > 0.0
    }

    /// The voltages its locomotives work with, or none if it can go without a wire.
    pub fn needed_supply(&self) -> Option<String> {
        super::power_supply::need_of(self.vehicles())
    }

    /// In metres per second.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn trip(&self) -> Option<&Trip> {
        self.trip.as_ref()
    }

    /// The points it goes to after its trip.
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// Whether it waits aside: a locomotive for a train that is to take it on, or a train for its next departure.
    pub fn is_spare(&self) -> bool {
        self.is_spare
    }

    /// The category the player has given it.
    pub fn category(&self) -> Option<i32> {
        self.category
    }

    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// Metres driven since it was placed.
    pub fn driven(&self) -> f32 {
        self.driven
    }

    /// Seconds spent on the move since it was placed.
    pub fn driving_time(&self) -> f32 {
        self.driving_time
    }

    /// In km/h, for the track under the whole train.
    pub fn allowed_speed(&self) -> i32 {
        let steps = self.steps.iter().map(|s| s.limit);
        let switches = self.switches.iter().map(|s| s.speed);
        let speed = steps.chain(switches).fold(slower(self.section_speed, self.top_speed), slower);
        let is_shunting = self.trip.as_ref().is_some_and(|trip| trip.is_shunting);
        if is_shunting { slower(speed, self.shunting_speed()) } else { speed }
    }

    /// The most in km/h while shunting (SŽ D1, article 237): less if nobody drives from the leading vehicle.
    pub fn shunting_speed(&self) -> i32 {
        let leading = if self.is_reversed { self.cars.last() } else { self.cars.first() };
        let has_cab = leading.is_some_and(|car| car.vehicle.has_cab_at(car.is_turned == self.is_reversed));
        if has_cab { SHUNTING_SPEED } else { PUSHING_SPEED }
    }

    /// What became of the last trip.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The last vehicle leads.
    pub fn is_reversed(&self) -> bool {
        self.is_reversed
    }

    /// Segments under the train from its end to its leading end, in the direction of travel.
    pub fn way(&self) -> &[TrainStep] {
        &self.steps
    }

    /// Metres from the start of the last step to the leading end.
    pub fn front(&self) -> f32 {
        self.front
    }

    pub fn segments(&self) -> impl Iterator<Item = i32> + '_ {
        self.steps.iter().map(|s| s.travel.segment_id)
    }

    /// What is under its leading end.
    pub(super) fn head(&self) -> TrackTravel {
        self.steps[self.steps.len() - 1].travel
    }

    /// What is under its other end.
    pub(super) fn rear(&self) -> TrackTravel {
        self.steps[0].travel
    }

    pub(super) fn is_on(&self, segment_id: i32) -> bool {
        self.segments().any(|id| id == segment_id)
    }
}
