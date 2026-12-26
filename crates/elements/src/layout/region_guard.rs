//! Which members keep a subtree on ordinary boxes: each needs box state
//! of its own that a region's record does not hold.

use vapors_dom::NodeId;

use super::Refused;
use crate::document::Document;
use crate::layout::Key;
use crate::style::Used;

impl Document {
    /// `Ok` when `root` neither clips nor scrolls its members
    /// (`region_style::root_style`).
    pub(super) fn admit_root(&self, root: NodeId) -> Result<(), Refused> {
        let used = self.used_of(root).ok_or(Refused::Unresolved(root))?;
        super::guard_style::root_style(root, used)
    }

    /// `Ok` when `node`, a descendant of the root, needs no box state of
    /// its own (`region_style`); else the first reason it does.
    pub(super) fn admit(&self, node: NodeId) -> Result<(), Refused> {
        // No test builds an element without a used style; refused so
        // an unknown style is never admitted as plain.
        let used = self.used_of(node).ok_or(Refused::Unresolved(node))?;
        let placed = &self.boxes.placed;
        let own = placed
            .slots
            .of(Key::Element(node))
            .map(|slot| &placed.boxes[slot]);
        super::guard_style::member(node, used, own)
    }

    /// Passes over `node`, which has no box, when its style is
    /// `display: none`; else refuses it as not placed, or unresolved
    /// without a style.
    pub(super) fn undisplayed(&self, node: NodeId) -> Result<(), Refused> {
        let used = self.used_of(node).ok_or(Refused::Unresolved(node))?;
        if used.layout.display == taffy::Display::None {
            Ok(())
        } else {
            Err(Refused::Unplaced(node))
        }
    }

    pub(super) fn used_of(&self, node: NodeId) -> Option<&Used> {
        self.kept
            .as_ref()?
            .used
            .get(&node)
            .map(std::convert::AsRef::as_ref)
    }
}
