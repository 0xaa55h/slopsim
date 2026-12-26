//! The categories of trains, in the order of their importance. The player can change them.

use serde::{Deserialize, Serialize};

/// The most letters the name of a category has.
pub const LONGEST_CATEGORY_NAME: usize = 20;

/// What a train is by itself, when the player has given it no category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Passenger,
    Freight,
    /// Locomotives alone.
    Engine,
    /// Whatever shunts, as long as it does.
    Shunting,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Category {
    pub id: i32,
    pub name: String,
    /// The trains that are in it by themselves. There is always one category for each role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

/// All of them, the most important first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Categories(Vec<Category>);

impl Default for Categories {
    fn default() -> Self {
        let names = ["IC", "EC", "SC", "RJ", "rj", "NJ", "EN", "R", "Sp"].map(|name| (name, None));
        let roles = [
            ("Os", Some(Role::Passenger)),
            ("Nákladní", Some(Role::Freight)),
            ("Samotná lokomotiva", Some(Role::Engine)),
            ("Posun", Some(Role::Shunting)),
        ];
        let all = names.into_iter().chain(roles);
        Self(all.zip(1..).map(|((name, role), id)| Category { id, name: name.into(), role }).collect())
    }
}

impl Categories {
    pub fn all(&self) -> &[Category] {
        &self.0
    }

    pub fn get(&self, id: i32) -> Option<&Category> {
        self.0.iter().find(|category| category.id == id)
    }

    /// Smaller for more important ones.
    pub fn rank(&self, id: i32) -> usize {
        self.0.iter().position(|category| category.id == id).unwrap_or(self.0.len())
    }

    pub fn of_role(&self, role: Role) -> i32 {
        self.0.iter().find(|category| category.role == Some(role)).expect("there is one for each role").id
    }

    /// Moves a category by one place.
    pub fn shift(&mut self, id: i32, is_up: bool) {
        let at = self.rank(id);
        let to = if is_up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(to) = to.filter(|to| at < self.0.len() && *to < self.0.len()) {
            self.0.swap(at, to);
        }
    }

    /// Adds a category before those that trains have by themselves. Returns its number, or none if the name will not do.
    pub fn add(&mut self, name: &str) -> Option<i32> {
        let name = self.clean(name, None)?;
        let id = self.0.iter().map(|category| category.id).max().unwrap_or(0) + 1;
        let at = self.0.iter().position(|category| category.role.is_some()).unwrap_or(self.0.len());
        self.0.insert(at, Category { id, name, role: None });
        Some(id)
    }

    /// Whether the name will do.
    pub fn rename(&mut self, id: i32, name: &str) -> bool {
        let Some(name) = self.clean(name, Some(id)) else { return false };
        let at = self.rank(id);
        self.0.get_mut(at).map(|category| category.name = name).is_some()
    }

    pub fn can_remove(&self, id: i32) -> bool {
        self.get(id).is_some_and(|category| category.role.is_none())
    }

    pub(super) fn remove(&mut self, id: i32) -> bool {
        let can_remove = self.can_remove(id);
        self.0.retain(|category| category.id != id || !can_remove);
        can_remove
    }

    /// Whether each role has its category, and every number and name is there only once.
    pub(crate) fn is_whole(&self) -> bool {
        let roles = [Role::Passenger, Role::Freight, Role::Engine, Role::Shunting];
        let is_only = |i: usize, category: &Category| {
            !self.0[..i].iter().any(|other| other.id == category.id || other.name == category.name)
        };
        roles.iter().all(|role| self.0.iter().filter(|c| c.role == Some(*role)).count() == 1)
            && self.0.iter().enumerate().all(|(i, category)| is_only(i, category))
    }

    /// A name without needless blanks, or none if it is empty or another category has it.
    fn clean(&self, name: &str, own: Option<i32>) -> Option<String> {
        let words: Vec<&str> = name.split_whitespace().collect();
        let name: String = words.join(" ").chars().take(LONGEST_CATEGORY_NAME).collect();
        let is_taken = self.0.iter().any(|category| Some(category.id) != own && category.name == name);
        (!name.is_empty() && !is_taken).then_some(name)
    }
}
