//! A share key (`share.rs`): what one shared style is for. An element's
//! key is read in place from the element (`ShareKeyRef`) to look its
//! style up, and made into an owned `ShareKey` only when a style is
//! kept under it. A restyle looked every keyed element up by an owned
//! key, which copied each of the element's `style:` binding texts and
//! selected attributes to be dropped after the lookup; nearly every
//! lookup of an update that shows a list finds its style.
//!
//! One function hashes both forms and one compares them, so a key read
//! in place finds exactly what its owned key was kept under
//! (`share_key_tests.rs`).

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};
use vapors_css::tree::States;
use vapors_dom::{BoundProperty, SCOPE_ATTRIBUTE};

use crate::attributes::Attributes;

/// What one shared style is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShareKey {
    /// The template key's address.
    pub(crate) key: usize,
    /// The parent's kept style's address; 0 without a parent style.
    pub(crate) parent: usize,
    pub(crate) states: States,
    /// Which `class:` directives are on.
    pub(crate) toggles: u64,
    /// The declarations of the element's `style:` bindings, in property
    /// order: one style per distinct value, the key and its winners shared.
    pub(crate) bound: Box<[String]>,
    /// The element's attributes any sheet selects by name, with values.
    pub(crate) attributes: Box<[(String, String)]>,
}

/// An element's share key read in place: the same fields, the texts
/// borrowed from the element.
#[derive(Clone, Copy)]
pub(crate) struct ShareKeyRef<'a> {
    pub(crate) key: usize,
    pub(crate) parent: usize,
    pub(crate) states: States,
    pub(crate) toggles: u64,
    /// The element's `style:` bindings, in property order.
    pub(crate) bound: &'a [(BoundProperty, String)],
    /// The element's attributes, of which the key holds those in
    /// `selected` but `class` and the scope attribute, which the
    /// template key fixes. The SVG presentation attributes, which set
    /// styles, are fixed by the key too: `StyleKey::refusal` refuses
    /// setting them on a keyed svg or path, so they are literals of it.
    pub(crate) attributes: &'a Attributes,
    /// Every attribute name a selector of any sheet reads.
    pub(crate) selected: &'a BTreeSet<String>,
}

type Fixed = (usize, usize, States, u64);

/// The hash of a key's parts, for both forms: each list's texts, then
/// how many it held, so a text moved from one list to the other hashes
/// otherwise.
fn hash_of<'a>(
    fixed: Fixed,
    bound: impl Iterator<Item = &'a str>,
    attributes: impl Iterator<Item = (&'a str, &'a str)>,
) -> u64 {
    let mut hasher = FxHasher::default();
    fixed.hash(&mut hasher);
    let mut count = 0usize;
    for text in bound {
        text.hash(&mut hasher);
        count += 1;
    }
    count.hash(&mut hasher);
    count = 0;
    for pair in attributes {
        pair.hash(&mut hasher);
        count += 1;
    }
    count.hash(&mut hasher);
    hasher.finish()
}

impl ShareKey {
    fn fixed(&self) -> Fixed {
        (self.key, self.parent, self.states, self.toggles)
    }

    fn bound(&self) -> impl Iterator<Item = &str> {
        self.bound.iter().map(String::as_str)
    }

    fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.attributes.iter()).map(|(name, value)| (name.as_str(), value.as_str()))
    }

    /// The key's hash, which is that of the element's key read in place.
    pub(crate) fn hash(&self) -> u64 {
        hash_of(self.fixed(), self.bound(), self.attributes())
    }
}

impl<'a> ShareKeyRef<'a> {
    fn fixed(&self) -> Fixed {
        (self.key, self.parent, self.states, self.toggles)
    }

    fn bound(&self) -> impl Iterator<Item = &'a str> {
        self.bound.iter().map(|(_, text)| text.as_str())
    }

    fn attributes(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        let selected = self.selected;
        (self.attributes.iter()).filter(move |(name, _)| {
            selected.contains(*name) && *name != "class" && *name != SCOPE_ATTRIBUTE
        })
    }

    /// The key's hash, which is that of the owned key made from it.
    pub(crate) fn hash(&self) -> u64 {
        hash_of(self.fixed(), self.bound(), self.attributes())
    }

    /// Whether `owned` is this key: every field equal, the texts read
    /// where they are.
    pub(crate) fn is(&self, owned: &ShareKey) -> bool {
        self.fixed() == owned.fixed()
            && self.bound().eq(owned.bound())
            && self.attributes().eq(owned.attributes())
    }

    /// The key with another parent address.
    pub(crate) fn with_parent(self, parent: usize) -> Self {
        Self { parent, ..self }
    }

    /// The key owned, its texts copied: made to keep something under it.
    pub(crate) fn owned(self) -> ShareKey {
        #[cfg(test)]
        OWNED.with(|owned| owned.set(owned.get() + 1));
        ShareKey {
            key: self.key,
            parent: self.parent,
            states: self.states,
            toggles: self.toggles,
            bound: self.bound().map(str::to_owned).collect(),
            attributes: (self.attributes())
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many owned keys this thread has made from keys read in place.
    static OWNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many owned keys this thread has made from keys read in place,
/// for the tests of the lookups that must make none.
#[cfg(test)]
pub(crate) fn keys_owned() -> usize {
    OWNED.with(std::cell::Cell::get)
}

/// What is kept by share key: found by an element's key read in place,
/// kept under its owned key. By the key's hash, the keys of one hash
/// in a list.
#[derive(Debug)]
pub(crate) struct Keyed<V> {
    by_hash: FxHashMap<u64, Vec<(ShareKey, V)>>,
}

impl<V> Default for Keyed<V> {
    fn default() -> Self {
        Self {
            by_hash: FxHashMap::default(),
        }
    }
}

impl<V> Keyed<V> {
    /// The keys kept, for tests.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.by_hash.values().map(Vec::len).sum()
    }

    /// What is kept for `key`, if anything.
    pub(crate) fn get(&self, key: &ShareKeyRef<'_>) -> Option<&V> {
        let held = self.by_hash.get(&key.hash())?;
        held.iter()
            .find(|(owned, _)| key.is(owned))
            .map(|(_, value)| value)
    }

    /// Keeps `value` for `key`, in place of what it held.
    pub(crate) fn insert(&mut self, key: ShareKey, value: V) {
        let held = self.by_hash.entry(key.hash()).or_default();
        match held.iter_mut().find(|(owned, _)| *owned == key) {
            Some(entry) => entry.1 = value,
            None => held.push((key, value)),
        }
    }

    /// Drops every value `keep` refuses.
    /// Keeps the values `keep` answers true for; whether any was
    /// dropped.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&V) -> bool) -> bool {
        let mut dropped = false;
        self.by_hash.retain(|_, held| {
            let before = held.len();
            held.retain(|(_, value)| keep(value));
            dropped |= held.len() != before;
            !held.is_empty()
        });
        dropped
    }
}

#[cfg(test)]
#[path = "share_key_tests.rs"]
mod tests;
