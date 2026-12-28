//! Which letter does what. The player may change it.

use crate::tools::TrackMode;
use crate::tools::mode::every_tool;
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key as Meaning, KeyCode, KeyboardInput};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

const COUNT: usize = 26;

/// Where the letters are on a keyboard, named after an American one.
const PLACES: [KeyCode; COUNT] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];

/// What a letter can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    MoveUp,
    MoveLeft,
    MoveDown,
    MoveRight,
    TurnLeft,
    TurnRight,
    Tool(TrackMode),
    /// Changes how the chosen tool works.
    Vary,
    ShowRoster,
    ShowStations,
    ShowNextTunnel,
    Film,
    ShowGrid,
}

/// Every action with its name in the file of settings, what the player calls it, and its usual letter.
static ACTIONS: LazyLock<Vec<(Action, String, &'static str, char)>> = LazyLock::new(|| {
    let camera = [
        (Action::MoveUp, "Pohled nahoru", 'W'),
        (Action::MoveLeft, "Pohled doleva", 'A'),
        (Action::MoveDown, "Pohled dolů", 'S'),
        (Action::MoveRight, "Pohled doprava", 'D'),
        (Action::TurnLeft, "Otočit pohled doleva", 'Q'),
        (Action::TurnRight, "Otočit pohled doprava", 'E'),
    ];
    let others = [
        (Action::Vary, "Jiná možnost nástroje", 'R'),
        (Action::ShowRoster, "Správce vozů", 'F'),
        (Action::ShowStations, "Správce stanic", 'Z'),
        (Action::ShowNextTunnel, "Další tunel", 'H'),
        (Action::Film, "Filmový pohled", 'K'),
        (Action::ShowGrid, "Mřížka", 'G'),
    ];
    let tools = every_tool().filter_map(|tool| Some((Action::Tool(tool.mode), tool.name, tool.key?)));
    let all = camera.into_iter().chain(tools).chain(others);
    let id = |action| if let Action::Tool(mode) = action { format!("{mode:?}") } else { format!("{action:?}") };
    all.map(|(action, name, letter)| (action, id(action), name, letter)).collect()
});

impl Action {
    pub fn all() -> impl Iterator<Item = Self> {
        ACTIONS.iter().map(|(action, ..)| *action)
    }

    pub fn name(self) -> &'static str {
        ACTIONS[self.index()].2
    }

    fn index(self) -> usize {
        ACTIONS.iter().position(|(action, ..)| *action == self).expect("every action is in the list")
    }
}

/// A key with a letter. Keyboards have some letters in other places than the American one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    letter: char,
    place: char,
}

impl Key {
    /// None if it has no letter that can be used.
    pub fn pressed(input: &KeyboardInput) -> Option<Self> {
        let Meaning::Character(text) = &input.logical_key else { return None };
        let letter = text.chars().next()?.to_ascii_uppercase();
        let place = PLACES.iter().position(|place| *place == input.key_code);
        let place = place.map_or(letter, |i| (b'A' + i as u8) as char);
        letter.is_ascii_uppercase().then_some(Self { letter, place })
    }

    /// One letter, or two if it is in the place of another one.
    fn read(text: &str) -> Option<Self> {
        let mut letters = text.chars();
        let letter = letters.next()?;
        let place = letters.next().unwrap_or(letter);
        let is_right = letters.next().is_none() && letter.is_ascii_uppercase() && place.is_ascii_uppercase();
        is_right.then_some(Self { letter, place })
    }

    fn write(self) -> String {
        if self.letter == self.place { self.letter.into() } else { [self.letter, self.place].iter().collect() }
    }
}

/// The key of every action. No two have the same one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, String>", into = "BTreeMap<String, String>")]
pub struct Keys([Key; COUNT]);

impl Default for Keys {
    fn default() -> Self {
        Self(std::array::from_fn(|i| Key { letter: ACTIONS[i].3, place: ACTIONS[i].3 }))
    }
}

impl From<BTreeMap<String, String>> for Keys {
    fn from(written: BTreeMap<String, String>) -> Self {
        let mut keys = Self::default();
        for (i, (_, id, ..)) in ACTIONS.iter().enumerate() {
            if let Some(key) = written.get(id).and_then(|text| Key::read(text)) {
                keys.0[i] = key;
            }
        }
        let letters: HashSet<char> = keys.0.iter().map(|key| key.letter).collect();
        let places: HashSet<char> = keys.0.iter().map(|key| key.place).collect();
        if letters.len() == COUNT && places.len() == COUNT { keys } else { Self::default() }
    }
}

impl From<Keys> for BTreeMap<String, String> {
    fn from(keys: Keys) -> Self {
        ACTIONS.iter().zip(keys.0).map(|((_, id, ..), key)| (id.clone(), key.write())).collect()
    }
}

impl Keys {
    pub fn letter(&self, action: Action) -> char {
        self.0[action.index()].letter
    }

    /// Puts the right letter into a text that says what [`Action::Vary`] does.
    pub fn fill_in(&self, text: &str) -> String {
        text.replace("{R}", &self.letter(Action::Vary).to_string())
    }

    pub fn action_of(&self, letter: char) -> Option<Action> {
        self.0.iter().position(|key| key.letter == letter).map(|i| ACTIONS[i].0)
    }

    /// Those that are held or watched every frame go by their place.
    pub fn code(&self, action: Action) -> KeyCode {
        PLACES[(self.0[action.index()].place as u8 - b'A') as usize]
    }

    pub fn is_held(&self, action: Action, input: &ButtonInput<KeyCode>) -> bool {
        input.pressed(self.code(action))
    }

    pub fn is_tapped(&self, action: Action, input: &ButtonInput<KeyCode>) -> bool {
        input.just_pressed(self.code(action))
    }

    /// Gives an action another key. Whatever had that one gets the key it had until now.
    pub fn assign(&mut self, action: Action, key: Key) {
        let own = action.index();
        let old = self.0[own];
        if let Some(other) = self.0.iter().position(|other| other.letter == key.letter) {
            self.0[other].letter = old.letter;
        }
        if let Some(other) = self.0.iter().position(|other| other.place == key.place) {
            self.0[other].place = old.place;
        }
        self.0[own] = key;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Key {
        Key::read(text).unwrap()
    }

    #[test]
    fn every_letter_does_something() {
        let keys = Keys::default();
        assert_eq!(ACTIONS.len(), COUNT);
        assert!(('A'..='Z').all(|letter| keys.action_of(letter).is_some()));
        assert_eq!(keys.action_of('T'), Some(Action::Tool(TrackMode::Lay)));
        assert_eq!(keys.code(Action::MoveUp), KeyCode::KeyW);
    }

    #[test]
    fn a_changed_key_is_swapped() {
        let mut keys = Keys::default();
        keys.assign(Action::Tool(TrackMode::Lay), key("K"));
        assert_eq!(keys.action_of('K'), Some(Action::Tool(TrackMode::Lay)));
        assert_eq!(keys.action_of('T'), Some(Action::Film));
        keys.assign(Action::Film, key("T"));
        assert_eq!(keys.letter(Action::Film), 'T', "its own key changes nothing");
        assert!(('A'..='Z').all(|letter| keys.action_of(letter).is_some()));
    }

    #[test]
    fn a_czech_keyboard_has_two_letters_elsewhere() {
        let mut keys = Keys::default();
        keys.assign(Action::MoveUp, key("ZY"));
        assert_eq!((keys.letter(Action::MoveUp), keys.code(Action::MoveUp)), ('Z', KeyCode::KeyY));
        let places: HashSet<char> = keys.0.iter().map(|key| key.place).collect();
        assert_eq!(places.len(), COUNT, "every place is still used once");
    }

    #[test]
    fn they_are_written_and_read() {
        let mut keys = Keys::default();
        keys.assign(Action::MoveUp, key("ZY"));
        let text = serde_json::to_string(&keys).unwrap();
        assert_eq!(serde_json::from_str::<Keys>(&text).unwrap(), keys);
        let twice = r#"{"MoveUp": "K", "Film": "K"}"#;
        assert_eq!(serde_json::from_str::<Keys>(twice).unwrap(), Keys::default(), "two with one key are refused");
        assert_eq!(serde_json::from_str::<Keys>(r#"{"Fly": "7", "Film": "é"}"#).unwrap(), Keys::default());
    }
}
