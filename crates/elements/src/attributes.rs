//! An element's attributes: its names and their texts, read by name and
//! iterated in name order (`html.rs` serialises them so, and the kept
//! check answers and the share key compare them so).

use std::collections::BTreeMap;

/// The attributes of one element.
#[derive(Debug, Default)]
pub(crate) struct Attributes {
    held: BTreeMap<String, String>,
}

impl Attributes {
    /// The text of `name`, when the element has it.
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.held.get(name).map(String::as_str)
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.held.contains_key(name)
    }

    /// Each (name, text), in name order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.held.iter()).map(|(name, text)| (name.as_str(), text.as_str()))
    }

    /// Each name, in order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.held.keys().map(String::as_str)
    }

    /// Gives `name` the text `text`: an attribute held already keeps its
    /// name and takes the text, else it is added.
    pub(crate) fn set(&mut self, name: &str, text: String) {
        match self.held.get_mut(name) {
            Some(held) => *held = text,
            None => {
                self.held.insert(name.to_owned(), text);
            }
        }
    }
}

impl FromIterator<(String, String)> for Attributes {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(pairs: I) -> Self {
        Self {
            held: pairs.into_iter().collect(),
        }
    }
}

impl std::ops::Index<&str> for Attributes {
    type Output = str;

    /// # Panics
    /// When the element has no `name`: the caller checked it has.
    fn index(&self, name: &str) -> &str {
        &self.held[name]
    }
}
