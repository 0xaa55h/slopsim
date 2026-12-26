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
}

/// How a tool is presented to the player.
#[derive(Debug)]
pub struct Tool {
    pub mode: TrackMode,
    pub icon: &'static str,
    pub name: &'static str,
    /// As written on the keyboard, not by its place: Z and Y trade places on Czech keyboards.
    pub key: char,
    help: &'static str,
}

impl Tool {
    pub fn tooltip(&self, keys: &Keys) -> String {
        format!("{} ({})\n{}", self.name, self.letter(keys), self.help(keys))
    }

    pub fn letter(&self, keys: &Keys) -> char {
        keys.letter(Action::Tool(self.mode))
    }

    pub fn help(&self, keys: &Keys) -> String {
        keys.fill_in(self.help)
    }
}

/// Tools behind one button of the bar, which goes to the one used last.
#[derive(Debug)]
pub struct Group {
    pub icon: &'static str,
    pub caption: &'static str,
    pub tools: &'static [Tool],
}

const fn tool(mode: TrackMode, icon: &'static str, name: &'static str, key: char, help: &'static str) -> Tool {
    Tool { mode, icon, name, key, help }
}

pub static GROUPS: [Group; 6] = [
    Group {
        icon: "lay",
        caption: "Koleje",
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
    },
    Group {
        icon: "signal",
        caption: "Návěstidla",
        tools: &[tool(TrackMode::Signal, "signal", "Návěstidla", 'N', "Klepni vedle koleje. {R} zvolí opačný směr.")],
    },
    Group {
        icon: "route",
        caption: "Doprava",
        tools: &[
            tool(
                TrackMode::Route,
                "route",
                "Cesta",
                'C',
                "Klepni na návěstidlo a potom na cíl. Klepnutím na začátek cestu zrušíš.",
            ),
            tool(TrackMode::Occupy, "occupy", "Obsadit", 'O', "Klepnutím úsek obsadíš nebo uvolníš."),
        ],
    },
    Group {
        icon: "train",
        caption: "Vlaky",
        tools: &[tool(TrackMode::Train, "train", "Vlaky", 'L', "Slož vlak a klepni na kolej. {R} ho otočí.")],
    },
    Group {
        icon: "scenery",
        caption: "Stavby a stromy",
        tools: &[
            tool(
                TrackMode::Platform,
                "platform",
                "Nástupiště",
                'B',
                "Klepni vedle koleje na začátek a konec, nebo táhni.",
            ),
            tool(
                TrackMode::Crosswalk,
                "crosswalk",
                "Přechod",
                'M',
                "Klepni před koleje a za ně, nebo táhni. Nástupiště se u něj samo sníží.",
            ),
            tool(
                TrackMode::Building,
                "building",
                "Budova",
                'I',
                "Klepni za nástupiště nebo vedle koleje. {R} ji otočí.",
            ),
            tool(TrackMode::Plant, "tree", "Stromy", 'Y', "Klepni nebo táhni, kde mají růst. {R} vybere jiný strom."),
        ],
    },
    Group {
        icon: "remove",
        caption: "Odstranit",
        tools: &[tool(
            TrackMode::Remove,
            "remove",
            "Odstranit",
            'X',
            "Klepni na to, co chceš odstranit. Stromy jdou kácet i tažením.",
        )],
    },
];

/// Chosen from the window of a train, not from the bar.
pub static ERRANDS: [Tool; 2] = [
    tool(
        TrackMode::Destination,
        "",
        "Naplánovat cestu",
        'J',
        "Klepni na kolej, návěstidlo nebo nástupiště, kde má vlak zastavit, nebo na vozy, které má zapřáhnout.",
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
            assert!(taken.insert(tool.key), "{} is taken", tool.key);
            assert_eq!(tool.mode.tool().map(|same| same.name), Some(tool.name));
        }
        assert!(TrackMode::Off.tool().is_none());
    }
}
