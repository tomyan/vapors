//! Each template key's attributes, built once per document: every
//! element of the key takes a copy of the list whose texts are shared
//! with the others, where it used to build each text again. Only texts
//! made from the key, which lives as long as the program, are kept, and
//! none is ever changed: a write gives the element its own text
//! (`attributes.rs`). Nothing here refers to a node, so there is
//! nothing to forget when one is removed.

use std::rc::Rc;

use rustc_hash::FxHashMap;
use vapors_dom::StyleKey;

use crate::attributes::Attributes;

/// The attributes of each key an element was made from.
#[derive(Debug, Default)]
pub(crate) struct KeyedTexts {
    /// By the key's address: a key is one static.
    by_key: FxHashMap<usize, Attributes>,
}

impl KeyedTexts {
    /// The attributes of a new element of `key`.
    pub(crate) fn of(&mut self, key: &'static StyleKey) -> Attributes {
        let address = std::ptr::from_ref(key) as usize;
        self.by_key
            .entry(address)
            .or_insert_with(|| built(key))
            .clone()
    }

    /// [`KeyedTexts::of`] for the compact paths (a row's composed views,
    /// its materialised elements), which keep `of` to the mount's one
    /// caller (`instance_materialise.rs`).
    pub(crate) fn compact_of(&mut self, key: &'static StyleKey) -> Attributes {
        let address = std::ptr::from_ref(key) as usize;
        self.by_key
            .entry(address)
            .or_insert_with(|| built(key))
            .compact_copy()
    }
}

/// `key`'s attributes, each text shared.
pub(crate) fn built(key: &StyleKey) -> Attributes {
    let mut attributes = Attributes::default();
    key.each_attribute(|name, text| attributes.set_shared(name, Rc::from(text)));
    attributes
}
