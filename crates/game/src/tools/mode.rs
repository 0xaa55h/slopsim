//! The tools there are, what they are called and which keys choose them.

use crate::keys::{Action, Keys};

/// What a click on the map does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TrackMode {
    /// Selects.
    #[default]
    Off,
    Lay,
    Paint,
    Remove,
    Signal,
    Route,
    Occupy,
    Crossover,
    Train,
    Destination,
    Couple,
    Platform,
    Crosswalk,
    Building,
    Plant,
    Ground,
}

/// How a tool is presented to the player.
#[derive(Debug)]
pub struct Tool {
    pub mode: TrackMode,
    pub icon: &'static str,
    pub name: &'static str,
    /// As written on the keyboard, not by its place: Z and Y trade places on Czech keyboards.
    /// None if it is only in the menu, as there are no more letters than these.
    pub key: Option<char>,
    help: &'static str,
}

impl Tool {
    pub fn tooltip(&self, keys: &Keys) -> String {
        match self.letter(keys) {
            Some(letter) => format!("{} ({letter})\n{}", self.name, self.help(keys)),
            None => format!("{}\n{}", self.name, self.help(keys)),
        }
    }

    pub fn letter(&self, keys: &Keys) -> Option<char> {
        self.key.map(|_| keys.letter(Action::Tool(self.mode)))
    }

    pub fn help(&self, keys: &Keys) -> String {
        keys.fill_in(self.help)
    }
}

/// Tools that are in one menu, and side by side in the tray.
#[derive(Debug)]
pub struct Group {
    pub tools: &'static [Tool],
}

const fn tool(mode: TrackMode, icon: &'static str, name: &'static str, key: char, help: &'static str) -> Tool {
    Tool { mode, icon, name, key: Some(key), help }
}

pub static TRACKS: Group = Group {
    tools: &[
        tool(
            TrackMode::Lay,
            "lay",
            "Kolej",
            'T',
            "Klepni na začátek a konec, nebo táhni. {R} změní stranu souběžných kolejí, Ctrl vypne přichytávání.",
        ),
        tool(
            TrackMode::Crossover,
            "crossover",
            "Spojka",
            'V',
            "Klepni mezi dvě rovnoběžné koleje. {R} zvolí druhou úhlopříčku.",
        ),
        tool(TrackMode::Paint, "refit", "Vybavení", 'P', "Klepni na kolej, kterou chceš přestavět."),
    ],
};

pub static TRAFFIC: Group = Group {
    tools: &[
        tool(TrackMode::Signal, "signal", "Návěstidla", 'N', "Klepni vedle koleje. {R} zvolí opačný směr."),
        tool(
            TrackMode::Route,
            "route",
            "Cesta",
            'C',
            "Klepni na návěstidlo a potom na cíl. Klepnutím na začátek cestu zrušíš.",
        ),
        tool(TrackMode::Occupy, "occupy", "Obsadit", 'O', "Klepnutím úsek obsadíš nebo uvolníš."),
    ],
};

pub static TRAINS: Group = Group {
    tools: &[tool(TrackMode::Train, "train", "Nový vlak", 'L', "Slož vlak a klepni na kolej. {R} ho otočí.")],
};

pub static LAND: Group = Group {
    tools: &[
        tool(TrackMode::Platform, "platform", "Nástupiště", 'B', "Klepni vedle koleje na začátek a konec, nebo táhni."),
        tool(
            TrackMode::Crosswalk,
            "crosswalk",
            "Přechod",
            'M',
            "Klepni před koleje a za ně, nebo táhni. Nástupiště se u něj samo sníží.",
        ),
        tool(TrackMode::Building, "building", "Budova", 'I', "Klepni za nástupiště nebo vedle koleje. {R} ji otočí."),
        tool(TrackMode::Plant, "tree", "Stromy", 'Y', "Klepni nebo táhni, kde mají růst. {R} vybere jiný strom."),
        Tool {
            key: None,
            ..tool(
                TrackMode::Ground,
                "ground",
                "Povrch",
                ' ',
                "Klepni nebo táhni, kde se má změnit. {R} vybere jiný povrch.",
            )
        },
    ],
};

pub static REMOVING: Group = Group {
    tools: &[tool(
        TrackMode::Remove,
        "remove",
        "Odstranit",
        'X',
        "Klepni na to, co chceš odstranit. Stromy jdou kácet i tažením.",
    )],
};

pub static GROUPS: [&Group; 5] = [&TRACKS, &TRAFFIC, &TRAINS, &LAND, &REMOVING];

/// Chosen from the window of a train, not from a menu.
pub static ERRANDS: [Tool; 2] = [
    tool(
        TrackMode::Destination,
        "",
        "Naplánovat cestu",
        'J',
        "Klepej na místa, kam má vlak postupně jet, nebo na vozy, které má zapřáhnout. Shift přepne na posun, pravým tlačítkem skončíš.",
    ),
    tool(TrackMode::Couple, "", "Zapřáhnout", 'U', "Klepni na stojící vozy. Vlak k nim dojede a zapřáhne je."),
];

impl TrackMode {
    /// None while nothing is chosen.
    pub fn tool(self) -> Option<&'static Tool> {
        every_tool().find(|tool| tool.mode == self)
    }

    /// Whether a train is about to be told where to go.
    pub fn is_errand(self) -> bool {
        matches!(self, Self::Destination | Self::Couple)
    }
}

pub fn every_tool() -> impl Iterator<Item = &'static Tool> {
    GROUPS.iter().flat_map(|group| group.tools).chain(&ERRANDS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_tool_has_a_key_of_its_own() {
        // These move the camera, open windows or work inside of tools.
        let mut taken: HashSet<char> = "WASDQEFHKR".chars().collect();
        for tool in every_tool() {
            assert!(tool.key.is_none_or(|key| taken.insert(key)), "{:?} is taken", tool.key);
            assert_eq!(tool.mode.tool().map(|same| same.name), Some(tool.name));
        }
        assert!(TrackMode::Off.tool().is_none());
    }
}
