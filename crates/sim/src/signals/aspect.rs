#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lamp {
    #[default]
    Off,
    On,
    Slow,
    Fast,
}

/// What a signal shows, following SŽ D1 articles 112, 113, 115, 120 and 121. White beside another
/// light tells that what is expected comes sooner than within braking distance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SignalAspect {
    pub upper_yellow: Lamp,
    pub green: Lamp,
    pub red: Lamp,
    pub white: Lamp,
    pub lower_yellow: Lamp,
    pub blue: Lamp,
    /// Adds the stripes or number under the lower yellow light.
    pub speed: i32,
    /// Adds the yellow number above the upper light.
    pub expect_120: bool,
}

impl SignalAspect {
    pub const DARK: Self = Self {
        upper_yellow: Lamp::Off,
        green: Lamp::Off,
        red: Lamp::Off,
        white: Lamp::Off,
        lower_yellow: Lamp::Off,
        blue: Lamp::Off,
        speed: 0,
        expect_120: false,
    };
    pub const STOP: Self = Self { red: Lamp::On, ..Self::DARK };
    pub const SHUNTING_ALLOWED: Self = Self { white: Lamp::On, ..Self::DARK };
    pub const SHUNTING_FORBIDDEN: Self = Self { blue: Lamp::On, ..Self::DARK };
    /// The light added to an ETCS stop marker.
    pub const ETCS_PROCEED: Self = Self { blue: Lamp::Slow, ..Self::DARK };

    /// Lets a train pass at stop, on sight (SŽ D1, article 138). An ETCS stop marker shows only the white light.
    pub fn call_on(is_marker: bool) -> Self {
        Self { red: if is_marker { Lamp::Off } else { Lamp::On }, white: Lamp::Slow, ..Self::DARK }
    }

    /// The upper light. Speed 0 means no restriction at the next signal.
    pub fn expecting(next_stops: bool, next_speed: i32) -> Self {
        let yellow = |upper_yellow| Self { upper_yellow, ..Self::DARK };
        let green = |green| Self { green, ..Self::DARK };
        match Self::announced(next_speed) {
            _ if next_stops => yellow(Lamp::On),
            0 => green(Lamp::On),
            40 => yellow(Lamp::Slow),
            60 => yellow(Lamp::Fast),
            80 => green(Lamp::Slow),
            100 => green(Lamp::Fast),
            _ => Self { expect_120: true, ..green(Lamp::Fast) },
        }
    }

    /// The speed the upper light tells to expect before a signal that gives this one. There is no light of its own for
    /// 30, 50, 70, 90 and 110 km/h (SŽ D1, article 113).
    pub fn announced(speed: i32) -> i32 {
        match speed {
            30 | 50 => 40,
            70 | 90 | 110 => speed - 10,
            _ => speed,
        }
    }

    /// Adds the lower light for the speed through the switches ahead. 0 adds nothing.
    pub fn with_speed(self, speed: i32) -> Self {
        if speed == 0 { self } else { Self { lower_yellow: Lamp::On, speed, ..self } }
    }

    /// What a curve without cant allows in km/h. 0.65 m/s2 sideways, the usual comfort limit:
    /// 190 m gives 40 km/h, 760 m gives 80.
    pub fn switch_speed(radius: f32) -> f32 {
        2.91 * radius.sqrt()
    }

    /// The fastest signalled speed for a switch leg of this radius, or 0 if it needs no restriction.
    pub fn speed_for_radius(radius: f32) -> i32 {
        let speed = Self::switch_speed(radius);
        if speed >= 160.0 {
            return 0;
        }
        // No switch is so tight that it would need 30.
        [120, 110, 100, 90, 80, 70, 60, 50].into_iter().find(|signalled| speed >= *signalled as f32).unwrap_or(40)
    }

    /// The Czech name of the aspect, as in SŽ D1.
    pub fn describe(&self) -> String {
        if *self == Self::DARK {
            return "Zhaslé".into();
        }
        if self.white == Lamp::Slow {
            return "Přivolávací návěst".into();
        }
        if self.red != Lamp::Off {
            return "Stůj".into();
        }
        match self.blue {
            Lamp::On => return "Posun zakázán".into(),
            Lamp::Slow => return "Jízda vlaku dovolena".into(),
            _ => {}
        }
        if *self == Self::SHUNTING_ALLOWED {
            return "Posun dovolen".into();
        }

        let (first, rest) = match (self.upper_yellow, self.green) {
            (Lamp::On, _) => ("V", "ýstraha"),
            (Lamp::Slow, _) => ("O", "čekávejte rychlost 40 km/h"),
            (Lamp::Fast, _) => ("O", "čekávejte rychlost 60 km/h"),
            (_, Lamp::Slow) => ("O", "čekávejte rychlost 80 km/h"),
            (_, Lamp::Fast) if self.expect_120 => ("O", "čekávejte rychlost 120 km/h"),
            (_, Lamp::Fast) => ("O", "čekávejte rychlost 100 km/h"),
            _ => ("V", "olno"),
        };
        let speed = self.speed;
        match (self.is_repeated(), speed) {
            (true, 0) => format!("Opakování návěsti {first}{rest}"),
            (true, _) => format!("Rychlost {speed} km/h a opakování návěsti {first}{rest}"),
            (false, 0) => format!("{first}{rest}"),
            (false, _) => format!("Rychlost {speed} km/h a {}{rest}", first.to_lowercase()),
        }
    }

    /// Whether white shines under the upper light, which makes the aspect a repeated one (SŽ D1, article 115).
    pub fn is_repeated(&self) -> bool {
        self.white == Lamp::On && *self != Self::SHUNTING_ALLOWED
    }
}
