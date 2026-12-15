//! What one rebuild builds its rows in (`rebuild.rs`, `put_owners`): a
//! boxes list filled for a row, drained into the slots, and filled
//! again for the next. A row's boxes are not counted before they are
//! built (an element with `display: none` makes none, inline children
//! join a run, an empty run makes none), so a list made for each row
//! was grown as it filled, at 4, 8, 16 and 32 boxes, each growth moving
//! the boxes built so far; one list reaches its size at the first rows
//! and is moved no more.
//!
//! `put_subtree`'s two lists by box index (keys, slots) are kept here
//! too, each sized exactly by the subtree's box count and made once a
//! row before.
//!
//! Scratch only: it is made by the rebuild that uses it and dropped
//! when that returns, and it is empty whenever a build takes it.

use super::LayoutBox;
use super::slots::Key;

/// The lists one rebuild fills for each subtree it builds.
pub(crate) struct BuildScratch {
    /// The subtree being built, in pre-order, its root first; empty
    /// between a put and the next build.
    pub(super) boxes: Vec<LayoutBox>,
    /// Each built box's key and the slot it goes to, by its index in
    /// `boxes`: what `Placed::put_subtree` works out for one subtree,
    /// emptied and filled again for the next.
    pub(super) keys: Vec<Key>,
    pub(super) to: Vec<usize>,
    /// The child boxes of the boxes a build has begun and not finished,
    /// innermost last (`boxes.rs`, `add_element`); empty outside a build.
    pub(super) children: Vec<usize>,
}

impl BuildScratch {
    /// Empty lists, for one rebuild or one build.
    pub(crate) fn new() -> Self {
        Self {
            boxes: Vec::new(),
            keys: Vec::new(),
            to: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Refuses a build into lists the last put left something in: its
    /// boxes would be put again under this subtree. Notes, for the
    /// tests, a build that starts with no storage to build into.
    pub(super) fn taken_empty(&self) {
        let unmade = [
            self.boxes.capacity(),
            self.keys.capacity(),
            self.to.capacity(),
        ];
        for _ in unmade.iter().filter(|&&capacity| capacity == 0) {
            super::boxes::note_list();
        }
        debug_assert!(
            self.children.is_empty(),
            "a build was given a stack of open child lists still holding {}: `add_element` takes \
             each box's children off it (layout/boxes.rs)",
            self.children.len()
        );
        debug_assert!(
            self.boxes.is_empty() && self.keys.is_empty() && self.to.is_empty(),
            "a build was given lists still holding {} boxes, {} keys and {} slots of the subtree \
             built before: `Placed::put_subtree` empties them (layout/build_scratch.rs)",
            self.boxes.len(),
            self.keys.len(),
            self.to.len()
        );
    }
}
