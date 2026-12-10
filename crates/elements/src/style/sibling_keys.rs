//! Which of the siblings `SiblingDeps` reaches can be restyled by the
//! change (entry 321, action 154): a selector group's reach matters only
//! to an element that can match the group's last compound, so a reached
//! sibling is marked only when it carries the tag, id and classes of
//! one such compound. A compound with none of them (universal,
//! `:not()` or attributes alone), and a reach through a nested
//! selector with combinators, keep every reached sibling marked.
//! Kept once per sheet added, as `SiblingDeps` is; a sheet added marks
//! every element, so the keys never change within an update's marks.
//! Which siblings they match changes with a sibling's tag, id or class,
//! and every such write marks that sibling itself (`mark_changed`), so
//! one skipped here and keyed later in the update is still restyled.

use vapors_css::ast::Stylesheet;
use vapors_css::selector::{Compound, Element, Selector};

use super::sibling_deps::group_reaches;

/// The keys of the compounds that sibling-reaching groups end in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SiblingKeys {
    /// Some reaching compound has no key: every reached sibling counts.
    every: bool,
    keys: Vec<Key>,
}

impl SiblingKeys {
    /// These keys and `sheet`'s.
    pub(crate) fn with(mut self, sheet: &Stylesheet) -> Self {
        for rule in &sheet.rules {
            self.add(&rule.selector);
        }
        self
    }

    fn add(&mut self, selector: &Selector) {
        for reach in group_reaches(selector) {
            self.every |= reach.nested;
            if !reach.own {
                continue;
            }
            match Key::of(reach.last) {
                Some(key) if !self.keys.contains(&key) => self.keys.push(key),
                Some(_) => {}
                None => self.every = true,
            }
        }
    }

    /// Whether a reached sibling `element` can match a reaching
    /// compound, so its style can change with its siblings.
    pub(crate) fn may_restyle(&self, element: &impl Element) -> bool {
        self.every || self.keys.iter().any(|key| key.may_match(element))
    }
}

/// What an element must carry to match a compound, as the matcher
/// compares them (`vapors_css::selector::matching`): the tag, ASCII
/// case-insensitively, the id and every class.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

impl Key {
    /// `compound`'s key; none when it names no tag, id or class.
    fn of(compound: &Compound) -> Option<Self> {
        let keyed = compound.tag.is_some() || compound.id.is_some() || !compound.classes.is_empty();
        keyed.then(|| Self {
            tag: compound.tag.clone(),
            id: compound.id.clone(),
            classes: compound.classes.clone(),
        })
    }

    fn may_match(&self, element: &impl Element) -> bool {
        let tag = self.tag.as_ref();
        tag.is_none_or(|tag| tag.eq_ignore_ascii_case(element.tag_name()))
            && self.id.as_deref().is_none_or(|id| element.id() == Some(id))
            && self.classes.iter().all(|class| element.has_class(class))
    }
}

#[cfg(test)]
#[path = "sibling_keys_tests.rs"]
mod tests;
