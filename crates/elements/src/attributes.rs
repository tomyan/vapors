//! An element's attributes: its names and their texts, read by name and
//! iterated in name order (`html.rs` serialises them so, and the kept
//! check answers and the share key compare them so).
//!
//! They are held as one list sorted by name. An element has a handful,
//! so a lookup is a short search, and the list is one allocation where
//! a map allocates a node and each name. A name a template's key
//! carries is borrowed from the key; a name written at run time is
//! owned.

use std::borrow::Cow;

/// The attributes of one element.
#[derive(Debug, Default)]
pub(crate) struct Attributes {
    /// Sorted by name, each name once.
    held: Vec<(Cow<'static, str>, String)>,
}

impl Attributes {
    /// Where `name` is, or where it would go.
    fn place(&self, name: &str) -> Result<usize, usize> {
        self.held.binary_search_by(|(held, _)| (**held).cmp(name))
    }

    /// The text of `name`, when the element has it.
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        let at = self.place(name).ok()?;
        Some(&self.held[at].1)
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.place(name).is_ok()
    }

    /// Each (name, text), in name order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.held.iter()).map(|(name, text)| (&**name, text.as_str()))
    }

    /// Each name, in order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.held.iter().map(|(name, _)| &**name)
    }

    /// Gives `name` the text `text`: an attribute held already keeps its
    /// name and takes the text, else it is added.
    pub(crate) fn set(&mut self, name: &str, text: String) {
        match self.place(name) {
            Ok(at) => self.held[at].1 = text,
            Err(at) => self.held.insert(at, (Cow::Owned(name.to_owned()), text)),
        }
    }

    /// As `set`, for a name that lives as long as the program (a
    /// template key's): the name is borrowed, not copied.
    pub(crate) fn set_static(&mut self, name: &'static str, text: String) {
        match self.place(name) {
            Ok(at) => self.held[at].1 = text,
            Err(at) => self.held.insert(at, (Cow::Borrowed(name), text)),
        }
    }
}

impl FromIterator<(String, String)> for Attributes {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(pairs: I) -> Self {
        let mut attributes = Self::default();
        for (name, text) in pairs {
            attributes.set(&name, text);
        }
        attributes
    }
}

impl std::ops::Index<&str> for Attributes {
    type Output = str;

    /// # Panics
    /// When the element has no `name`: the caller checked it has.
    fn index(&self, name: &str) -> &str {
        self.get(name)
            .unwrap_or_else(|| panic!("the element has no {name} attribute"))
    }
}
