use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Catenary {
    #[default]
    None,
    Dc3kV,
    Ac25kV,
    /// A wire without voltage that keeps two systems apart. Trains coast under it with pantographs down.
    Neutral,
}

impl Catenary {
    pub fn voltage(self) -> &'static str {
        match self {
            Self::Dc3kV => "3 kV",
            Self::Ac25kV => "25 kV",
            Self::Neutral => "neutrální úsek",
            Self::None => "bez napětí",
        }
    }

    pub fn is_live(self) -> bool {
        matches!(self, Self::Dc3kV | Self::Ac25kV)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sleepers {
    #[default]
    Concrete,
    Wood,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackBed {
    #[default]
    Ballast,
    Slab,
}

/// What a segment is fitted with. Every combination is allowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TrackEquipment {
    pub catenary: Catenary,
    pub etcs: bool,
    pub sleepers: Sleepers,
    pub bed: TrackBed,
}

impl TrackEquipment {
    /// Plain track with a wire.
    pub fn wired(catenary: Catenary) -> Self {
        Self { catenary, ..Self::default() }
    }

    pub fn with_etcs(self) -> Self {
        Self { etcs: true, ..self }
    }
}
