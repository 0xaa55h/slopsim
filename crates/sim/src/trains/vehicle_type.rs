use crate::math::{Vec2, sum};
use crate::tracks::Catenary;
use std::f32::consts::PI;

/// Where the bogies of a vehicle stand, facing the way it faces, and the segment under its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance {
    pub front: Vec2,
    pub front_heading: f32,
    pub rear: Vec2,
    pub rear_heading: f32,
    pub segment_id: i32,
}

impl Stance {
    pub fn middle(&self) -> Vec2 {
        (self.front + self.rear) / 2.0
    }

    /// The same place for a vehicle that faces the other way.
    pub fn turned(&self) -> Self {
        Self {
            front: self.rear,
            front_heading: self.rear_heading + PI,
            rear: self.front,
            rear_heading: self.front_heading + PI,
            segment_id: self.segment_id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VehicleKind {
    Electric,
    Diesel,
    Railcar,
    Passenger,
    Freight,
}

/// A vehicle of the catalogue. There is one of each, however many of them drive around.
pub type Vehicle = &'static VehicleType;

/// What a wagon can carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// For use inside a sentence.
    pub name: &'static str,
    /// In tonnes.
    pub mass: f32,
}

/// A locomotive, railcar or wagon the planner offers: a class in one of its liveries. Lengths are in metres
/// over buffers and between bogie pivots, the speed in km/h, mass in tonnes, power in kW and pull
/// in kN; wagons have neither.
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleType {
    pub class: &'static str,
    pub livery: &'static str,
    pub kind: VehicleKind,
    /// The name of its picture, which also tells it from all others.
    pub icon: &'static str,
    pub length: f32,
    pub pivot_spacing: f32,
    pub top_speed: i32,
    pub mass: f32,
    pub power: f32,
    pub pull: f32,
    /// What an electric locomotive can draw its current from. Empty for all other vehicles.
    pub supplies: &'static [Catenary],
    /// What a wagon is for.
    pub purpose: &'static str,
    /// None for those that are always the same.
    pub load: Option<Load>,
    /// Whether the next car of a fixed unit belongs at its front or rear end. Such cars are never uncoupled.
    pub is_joined_ahead: bool,
    pub is_joined_behind: bool,
    /// It has a cab without being powered.
    pub is_control_car: bool,
    /// The cars behind this one, if it is the first of a unit. They are put in a train together.
    pub trailing: &'static [Vehicle],
}

impl VehicleType {
    pub fn name(&self) -> String {
        format!("{}, {}", self.class, self.livery)
    }

    pub fn is_powered(&self) -> bool {
        self.power > 0.0
    }

    /// Whether a train can be driven from there with this end leading.
    pub fn has_cab_at(&self, front: bool) -> bool {
        let is_joined = if front { self.is_joined_ahead } else { self.is_joined_behind };
        // A control car has only one, at the front unless the rest of its unit is there.
        let has_one = if self.is_control_car { front != self.is_joined_ahead } else { self.is_powered() };
        has_one && !is_joined
    }

    /// How well its brakes slow it down, in m/s².
    pub fn braking(&self) -> f32 {
        match self.kind {
            VehicleKind::Railcar => 0.8,
            VehicleKind::Passenger => 0.7,
            VehicleKind::Electric | VehicleKind::Diesel => 0.6,
            VehicleKind::Freight => 0.45,
        }
    }

    /// Seconds until its brakes bite fully.
    pub fn brake_delay(&self) -> f32 {
        match self.kind {
            VehicleKind::Railcar => 1.0,
            VehicleKind::Passenger => 2.0,
            VehicleKind::Electric | VehicleKind::Diesel => 1.5,
            VehicleKind::Freight => 4.0,
        }
    }

    /// Whether it is a locomotive that goes without a wire.
    pub fn needs_no_wire(&self) -> bool {
        self.is_powered() && self.supplies.is_empty()
    }

    /// Whether its engines work under this wire, or without one.
    pub fn works_under(&self, catenary: Catenary) -> bool {
        self.needs_no_wire() || (self.is_powered() && self.supplies.contains(&catenary))
    }

    /// What one gets by choosing it: the vehicle alone, or all cars of its unit.
    pub fn unit(&'static self) -> Vec<Vehicle> {
        std::iter::once(self).chain(self.trailing.iter().copied()).collect()
    }

    /// What it is and can do, in three lines.
    pub fn specification(&'static self) -> String {
        self.describe(&[self])
    }

    /// The same for the whole unit.
    pub fn unit_specification(&'static self) -> String {
        self.describe(&self.unit())
    }

    fn describe(&self, cars: &[Vehicle]) -> String {
        let total = |of: fn(&VehicleType) -> f32| sum(cars.iter().map(|c| of(c)));
        let kind = match self.kind {
            VehicleKind::Electric => {
                let voltages: Vec<_> = self.supplies.iter().map(|s| s.voltage()).collect();
                format!("Elektrická lokomotiva, jezdí jen pod trolejí {}", voltages.join(" a "))
            }
            VehicleKind::Diesel => "Dieselová lokomotiva, trolej nepotřebuje".into(),
            VehicleKind::Railcar if cars.len() > 1 => {
                format!("Motorová jednotka o {} vozech, trolej nepotřebuje", cars.len())
            }
            VehicleKind::Railcar if self.is_powered() => "Motorový vůz, trolej nepotřebuje".into(),
            _ => self.purpose.into(),
        };
        let engine = if self.is_powered() {
            format!(", výkon {} kW, tah {:.0} kN", grouped(total(|c| c.power)), total(|c| c.pull))
        } else {
            String::new()
        };
        let top_speed = cars.iter().map(|c| c.top_speed).min().unwrap_or(0);
        let length = format!("{:.1}", total(|c| c.length)).replace('.', ",");
        let mass = format!("{:.1}", total(|c| c.mass)).replace('.', ",");
        let mass = mass.trim_end_matches(",0");
        format!("{kind}\nNejvýš {top_speed} km/h{engine}\nDélka {length} m, hmotnost {mass} t")
    }
}

/// A whole number below a million, with a space that does not break between its thousands.
fn grouped(number: f32) -> String {
    let whole = number.round() as i32;
    if whole < 1000 { whole.to_string() } else { format!("{}\u{a0}{:03}", whole / 1000, whole % 1000) }
}

const CORPORATE: &str = "České dráhy";

/// A wagon without anything special, for the rest to be based on.
const PLAIN: VehicleType = VehicleType {
    class: "",
    livery: CORPORATE,
    kind: VehicleKind::Passenger,
    icon: "",
    length: 0.0,
    pivot_spacing: 0.0,
    top_speed: 0,
    mass: 0.0,
    power: 0.0,
    pull: 0.0,
    supplies: &[],
    purpose: "",
    load: None,
    is_joined_ahead: false,
    is_joined_behind: false,
    is_control_car: false,
    trailing: &[],
};

const ESO: VehicleType = VehicleType {
    class: "362 „Eso“",
    kind: VehicleKind::Electric,
    length: 16.8,
    pivot_spacing: 8.3,
    top_speed: 140,
    mass: 87.0,
    power: 3060.0,
    pull: 258.0,
    supplies: &[Catenary::Dc3kV, Catenary::Ac25kV],
    ..PLAIN
};
pub static ESO_ORIGINAL: VehicleType = VehicleType { livery: "Původní modro-žlutý", icon: "362_original", ..ESO };
pub static ESO_CESKE_DRAHY: VehicleType = VehicleType { icon: "362_cd", ..ESO };
pub static ESO_REGIOJET: VehicleType = VehicleType { livery: "RegioJet", icon: "362_regiojet", ..ESO };

// The same body and bogies as class 362, without the part for 25 kV.
const PERSHING: VehicleType = VehicleType {
    class: "163 „Peršing“",
    top_speed: 120,
    mass: 85.0,
    power: 3480.0,
    pull: 285.0,
    supplies: &[Catenary::Dc3kV],
    ..ESO
};
pub static PERSHING_GREEN: VehicleType = VehicleType { livery: "Zeleno-krémový", icon: "163_green", ..PERSHING };
pub static PERSHING_CESKE_DRAHY: VehicleType = VehicleType { icon: "163_cd", ..PERSHING };

// All liveries are sold as the same locomotive, although the real red one takes only 3 kV.
const SIEMENS: VehicleType = VehicleType {
    class: "384 „Vectron“",
    kind: VehicleKind::Electric,
    length: 18.98,
    pivot_spacing: 9.5,
    top_speed: 230,
    mass: 90.0,
    power: 6400.0,
    pull: 320.0,
    supplies: &[Catenary::Dc3kV, Catenary::Ac25kV],
    ..PLAIN
};
pub static VECTRON: VehicleType = VehicleType { icon: "384_cd", ..SIEMENS };
pub static VECTRON_CITIES: VehicleType = VehicleType { livery: "ČD, čtyři města", icon: "193_cd", ..SIEMENS };
pub static VECTRON_DB: VehicleType = VehicleType { livery: "DB Schenker", icon: "193_db", ..SIEMENS };
pub static VECTRON_CARGO: VehicleType = VehicleType { livery: "ČD Cargo", icon: "383_cdc", ..SIEMENS };

const TRAXX: VehicleType = VehicleType {
    class: "388 „Traxx“",
    kind: VehicleKind::Electric,
    length: 18.9,
    pivot_spacing: 10.44,
    top_speed: 160,
    mass: 90.0,
    power: 6000.0,
    pull: 320.0,
    supplies: &[Catenary::Dc3kV, Catenary::Ac25kV],
    ..PLAIN
};
pub static TRAXX_CARGO: VehicleType = VehicleType { livery: "ČD Cargo", icon: "388_cdc", ..TRAXX };
pub static TRAXX_REGIOJET: VehicleType = VehicleType { livery: "RegioJet", icon: "388_regiojet", ..TRAXX };

const BREJLOVEC: VehicleType = VehicleType {
    class: "754 „Brejlovec“",
    kind: VehicleKind::Diesel,
    length: 16.54,
    pivot_spacing: 9.0,
    top_speed: 100,
    mass: 74.4,
    power: 1325.0,
    pull: 215.0,
    ..PLAIN
};
pub static BREJLOVEC_CESKE_DRAHY: VehicleType = VehicleType { icon: "754_cd", ..BREJLOVEC };
pub static BREJLOVEC_WHITE_CABS: VehicleType = VehicleType { livery: "Bílé čelo", icon: "754_white", ..BREJLOVEC };

const CLASS_742: VehicleType = VehicleType {
    class: "742 „Kocour“",
    livery: "Červeno-žlutý",
    kind: VehicleKind::Diesel,
    icon: "742_red",
    length: 13.58,
    pivot_spacing: 6.7,
    top_speed: 90,
    mass: 64.0,
    power: 883.0,
    pull: 192.0,
    ..PLAIN
};
pub static KOCOUR: VehicleType = CLASS_742;
// The pull is that of the original; the frame, bogies and weight are kept.
pub static KOCOUR_REBUILT: VehicleType = VehicleType {
    class: "742.7 „Kocour“",
    livery: "ČD Cargo",
    icon: "7427_cdc",
    top_speed: 100,
    power: 1000.0,
    ..CLASS_742
};

const ZEHLICKA: VehicleType = VehicleType {
    class: "210 „Žehlička“",
    livery: "ČD Cargo",
    kind: VehicleKind::Electric,
    icon: "210_cdc",
    length: 14.40,
    pivot_spacing: 6.3,
    top_speed: 80,
    mass: 72.0,
    power: 880.0,
    pull: 164.0,
    supplies: &[Catenary::Ac25kV],
    ..PLAIN
};
pub static ZEHLICKA_111: VehicleType = VehicleType {
    class: "111 „Žehlička“",
    icon: "111_cdc",
    mass: 70.4,
    power: 872.0,
    pull: 188.0,
    supplies: &[Catenary::Dc3kV],
    ..ZEHLICKA
};
pub static ZEHLICKA_210: VehicleType = ZEHLICKA;
pub static ZEHLICKA_210_RED: VehicleType = VehicleType { livery: "Červený ČSD", icon: "210_red", ..ZEHLICKA };

pub static BPEE: VehicleType = VehicleType {
    class: "Bpee237",
    icon: "bpee_cd",
    length: 24.5,
    pivot_spacing: 17.2,
    top_speed: 160,
    mass: 43.0,
    purpose: "Vůz 2. třídy, 78 míst k sezení",
    ..PLAIN
};

pub static BMPZ: VehicleType = VehicleType {
    class: "Bmpz885 ComfortJet",
    icon: "bmpz_cd",
    length: 26.5,
    pivot_spacing: 19.0,
    top_speed: 230,
    mass: 49.5,
    purpose: "Vůz 2. třídy, 80 míst k sezení",
    ..PLAIN
};

pub static AFMPZ: VehicleType = VehicleType {
    class: "Afmpz ComfortJet",
    icon: "afmpz_cd",
    length: 26.85,
    pivot_spacing: 19.0,
    top_speed: 230,
    mass: 53.9,
    is_control_car: true,
    purpose: "Řídicí vůz 1. třídy, 44 míst k sezení",
    ..PLAIN
};

const LONG_COACH: VehicleType = VehicleType { length: 26.4, pivot_spacing: 19.0, top_speed: 160, ..PLAIN };
pub static BDMPEE: VehicleType = VehicleType {
    class: "Bdmpee233",
    icon: "bdmpee_cd",
    mass: 44.0,
    purpose: "Vůz 2. třídy, 80 míst k sezení a 4 místa pro kola",
    ..LONG_COACH
};

/// What Bdmpee233 was rebuilt from.
pub static BMEE: VehicleType = VehicleType {
    class: "Bmee248",
    livery: "Zeleno-bílý",
    icon: "bmee_green",
    mass: 40.0,
    purpose: "Vůz 2. třídy s oddíly, 66 míst k sezení",
    ..LONG_COACH
};

// Mass and seats are those of the most similar coaches of RegioJet, Bmz 21-90 with Bmpz 20-90 and Ampz 18-91.
const REGIOJET_COACH: VehicleType = VehicleType { livery: "RegioJet", top_speed: 200, ..LONG_COACH };
pub static BPMZ: VehicleType = VehicleType {
    class: "Bpmz",
    icon: "bpmz_regiojet",
    mass: 48.0,
    purpose: "Vůz 2. třídy, 80 míst k sezení",
    ..REGIOJET_COACH
};
pub static AVMZ: VehicleType = VehicleType {
    class: "Avmz",
    icon: "avmz_regiojet",
    mass: 47.0,
    purpose: "Vůz 1. třídy, 48 míst k sezení",
    ..REGIOJET_COACH
};

pub static OPEN_WAGON: VehicleType = VehicleType {
    class: "Eas-u",
    livery: "ČD Cargo",
    kind: VehicleKind::Freight,
    icon: "eas_cdc",
    length: 14.04,
    pivot_spacing: 9.0,
    top_speed: 120,
    mass: 21.96,
    purpose: "Otevřený vysokostěnný vůz na uhlí, šrot, dřevo a jiný sypký náklad, 72 m³",
    load: Some(Load { name: "uhlí", mass: 58.0 }),
    ..PLAIN
};

pub static FLAT_WAGON: VehicleType = VehicleType {
    class: "Rmms",
    livery: "ELZEL",
    kind: VehicleKind::Freight,
    icon: "rmms_elzel",
    length: 14.60,
    pivot_spacing: 9.0,
    top_speed: 120,
    mass: 20.26,
    purpose: "Plošinový vůz se sklopnými klanicemi na trubky, kmeny, ocel a stroje",
    load: Some(Load { name: "kmeny", mass: 50.0 }),
    ..PLAIN
};

// No data sheets were found of these very wagons, so their mass is that of others of the same type.
pub static COVERED_WAGON: VehicleType = VehicleType {
    class: "Habbillns",
    kind: VehicleKind::Freight,
    icon: "habbillns_cd",
    length: 23.264,
    pivot_spacing: 17.724,
    top_speed: 120,
    mass: 27.5,
    purpose: "Krytý vůz s posuvnými stěnami na desky, papír a zboží na paletách, 167 m³",
    load: Some(Load { name: "dřevotřískové desky", mass: 55.0 }),
    ..PLAIN
};

pub static CONTAINER_WAGON: VehicleType = VehicleType {
    class: "Sgnss",
    livery: "ČD Cargo",
    kind: VehicleKind::Freight,
    icon: "sgnss_cdc",
    length: 19.64,
    pivot_spacing: 14.2,
    top_speed: 120,
    mass: 20.0,
    purpose: "Plošinový vůz na kontejnery a výměnné nástavby, 60 stop",
    load: Some(Load { name: "kontejnery", mass: 45.0 }),
    ..PLAIN
};

pub static TANK_WAGON: VehicleType = VehicleType {
    class: "Zacns",
    livery: "ČD Cargo",
    kind: VehicleKind::Freight,
    icon: "zacns_cdc",
    length: 16.4,
    pivot_spacing: 11.36,
    top_speed: 120,
    mass: 22.5,
    purpose: "Cisternový vůz na naftu, benzin a topné oleje, 98 m³",
    load: Some(Load { name: "nafta", mass: 65.0 }),
    ..PLAIN
};

pub static ORCHESTRION: VehicleType = VehicleType {
    class: "810 „Orchestrion“",
    livery: "Červeno-krémový",
    kind: VehicleKind::Railcar,
    icon: "810_cd",
    length: 13.97,
    pivot_spacing: 8.0,
    top_speed: 80,
    mass: 20.0,
    power: 155.0,
    pull: 29.0,
    ..PLAIN
};

pub static TRAILER_010: VehicleType = VehicleType {
    class: "010",
    livery: "Červeno-krémový",
    icon: "010_cd",
    length: 13.97,
    pivot_spacing: 8.0,
    top_speed: 80,
    mass: 15.0,
    purpose: "Lehký přípojný vůz 2. třídy na lokálky, za motorový vůz 810",
    ..PLAIN
};

// Only the mass of whole units is published. The pull is what one driven axle can put on the rail.
const REGIONOVA: VehicleType = VehicleType {
    livery: "Žluto-zelený",
    kind: VehicleKind::Railcar,
    length: 14.22,
    pivot_spacing: 8.0,
    top_speed: 80,
    ..PLAIN
};
const REGIONOVA_DRIVEN: VehicleType = VehicleType { power: 242.0, pull: 33.0, ..REGIONOVA };

static CONTROL_914: VehicleType = VehicleType {
    class: "914 „Regionova“",
    icon: "914_cd",
    mass: 18.0,
    is_joined_ahead: true,
    is_control_car: true,
    purpose: "Řídicí vůz jednotky 814/914 s nízkou podlahou",
    ..REGIONOVA
};
pub static REGIONOVA_814: VehicleType = VehicleType {
    class: "814/914 „Regionova“",
    icon: "814_cd",
    mass: 21.6,
    is_joined_behind: true,
    trailing: &[&CONTROL_914],
    ..REGIONOVA_DRIVEN
};

static TRIO_MIDDLE: VehicleType = VehicleType {
    class: "014 „Regionova Trio“",
    icon: "014_cd",
    length: 13.97,
    mass: 18.1,
    is_joined_ahead: true,
    is_joined_behind: true,
    purpose: "Vložený vůz jednotky Regionova Trio s nízkou podlahou",
    ..REGIONOVA
};
const TRIO_END: VehicleType = VehicleType { class: "814.2 „Regionova Trio“", mass: 22.1, ..REGIONOVA_DRIVEN };
static TRIO_REAR: VehicleType = VehicleType { icon: "8142_rear_cd", is_joined_ahead: true, ..TRIO_END };
pub static REGIONOVA_TRIO: VehicleType =
    VehicleType { icon: "8142_cd", is_joined_behind: true, trailing: &[&TRIO_MIDDLE, &TRIO_REAR], ..TRIO_END };

/// Everything the player can put in a train. A new vehicle only has to be added here; the planner
/// groups them by kind and class.
pub static ALL_VEHICLES: [Vehicle; 34] = [
    &ESO_ORIGINAL,
    &ESO_CESKE_DRAHY,
    &ESO_REGIOJET,
    &PERSHING_CESKE_DRAHY,
    &PERSHING_GREEN,
    &VECTRON,
    &VECTRON_CITIES,
    &VECTRON_DB,
    &VECTRON_CARGO,
    &TRAXX_CARGO,
    &TRAXX_REGIOJET,
    &ZEHLICKA_111,
    &ZEHLICKA_210,
    &ZEHLICKA_210_RED,
    &BREJLOVEC_CESKE_DRAHY,
    &BREJLOVEC_WHITE_CABS,
    &KOCOUR,
    &KOCOUR_REBUILT,
    &ORCHESTRION,
    &REGIONOVA_814,
    &REGIONOVA_TRIO,
    &BPEE,
    &BMPZ,
    &AFMPZ,
    &BDMPEE,
    &BMEE,
    &BPMZ,
    &AVMZ,
    &TRAILER_010,
    &OPEN_WAGON,
    &FLAT_WAGON,
    &COVERED_WAGON,
    &CONTAINER_WAGON,
    &TANK_WAGON,
];

/// Every vehicle there is, also those that only come in a unit.
pub fn every_vehicle() -> impl Iterator<Item = Vehicle> {
    ALL_VEHICLES.iter().flat_map(|v| v.unit())
}

/// The vehicle with this picture, as saved games name them.
pub fn vehicle_named(icon: &str) -> Option<Vehicle> {
    every_vehicle().find(|v| v.icon == icon)
}
