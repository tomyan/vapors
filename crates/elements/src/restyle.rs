//! Restyle (F2c S7): each element's computed and used style is kept
//! between updates, and an update restyles only what the changes since
//! the last one marked (`restyle_pass`). A sheet added, another scale, a
//! size change after a kept style read the viewport size
//! (`Kept::stale_at`), or a failed restyle restyles everything.

use crate::node_map::{NodeMap, NodeSet};

use vapors_css::cascade::ComputedStyle;
use vapors_css::tree::States;
use vapors_dom::NodeId;

use crate::document::Document;
use crate::error::ElementError;
use crate::restyle_children::Walked;
use crate::restyle_children::removed_runs::Removed;
use crate::style::{Styles, UsedMap};
use crate::update::Viewport;

/// What changed since the last update.
#[derive(Default)]
pub(crate) struct Dirty {
    pub(crate) all: bool,
    /// Subtrees to restyle whole.
    pub(crate) roots: Vec<NodeId>,
    /// Elements to restyle, and their children's subtrees only if their
    /// own style changes.
    pub(crate) elements: Vec<NodeId>,
    /// A child was inserted, removed or moved and its siblings marked by what
    /// the sheets reach (`restyle_children`): debug builds check the
    /// restyle against a fresh one (`restyle_check`).
    pub(crate) narrowed: bool,
    /// The siblings an unbounded sibling walk reached this update
    /// (`restyle_children`).
    pub(crate) walked: Walked,
    /// Elements removed since their runs were last marked
    /// (`restyle_removed_runs.rs`).
    pub(crate) removed: Vec<Removed>,
}

impl Dirty {
    /// Whether nothing is to be restyled.
    pub(crate) fn is_empty(&self) -> bool {
        !self.all && self.roots.is_empty() && self.elements.is_empty() && self.removed.is_empty()
    }

    /// Everything: a sheet was added.
    pub(crate) fn everything(&mut self) {
        self.all = true;
    }

    /// `node` and its descendants.
    pub(crate) fn subtree(&mut self, node: NodeId) {
        self.roots.push(node);
    }

    /// `node`, and its descendants only if its style changes.
    pub(crate) fn element(&mut self, node: NodeId) {
        self.elements.push(node);
    }
}

/// The styles kept from the last update.
pub(crate) struct Kept {
    pub(crate) viewport: Viewport,
    pub(crate) initial: ComputedStyle,
    pub(crate) styles: Styles,
    pub(crate) used: UsedMap,
    /// Freed nodes whose `used` entries are still to be removed, while
    /// the document holds what it frees (`reclaim.rs`).
    pub(crate) used_forgotten: Vec<NodeId>,
    /// Each scene anchor's used style, in place of a `Used`
    /// (`restyle_scene`).
    pub(crate) scene: NodeMap<crate::style::SceneUsed>,
    /// Each element's refusals, kept until it is restyled again.
    pub(crate) refused: NodeMap<Vec<ElementError>>,
    /// Which elements the last update restyled: their computed styles,
    /// and so the addresses their calc handles hold, are new.
    pub(crate) restyled_nodes: NodeSet,
    /// The members of rows made ordinary since the last restyle with
    /// their styles taken from their instance (`instance_seed.rs`): the
    /// next restyle counts them restyled, so their styles are checked and
    /// their calcs kept as a restyled element's are. Unpinned defence
    /// (`Document::keep_seeded`).
    pub(crate) seeded: Vec<NodeId>,
    /// The calcs of the kept styles, by the handles boxes hold.
    pub(crate) calcs: crate::layout::Calcs,
    /// The styles keyed elements share (`restyle_share`).
    pub(crate) shared: crate::style::Shared,
    /// A restyle since these styles were started read the viewport
    /// size (`vapors_css::cascade::tracking_viewport_reads`): a
    /// `@media` size, aspect-ratio or orientation feature, whatever it
    /// answered, or a `vw` or `vh` length. Set by any restyle and
    /// cleared by none, so an element that no longer reads it still
    /// costs the next resize a fresh restyle
    /// (docs/plans/resize-keeps-styles.md, 4.2).
    pub(crate) read_viewport_size: bool,
}

impl Kept {
    /// Forgets which elements the last update restyled. A new set, not
    /// `clear`: a mount restyles every element, a cleared set keeps that
    /// capacity, and `rechecked` iterates the capacity on every update,
    /// O(elements) per edit (docs/plans/perf-finish-line.md, property 1).
    pub(crate) fn forget_restyled(&mut self) {
        self.restyled_nodes = NodeSet::default();
    }

    /// Whether these styles cannot be kept for `viewport`: its scale
    /// differs, or its size does and a kept style read the size.
    pub(crate) fn stale_at(&self, viewport: Viewport) -> bool {
        let scaled = !same(self.viewport.scale, viewport.scale);
        scaled || (self.read_viewport_size && self.resized_to(viewport))
    }

    /// Whether `viewport`'s size is another than these styles'.
    pub(crate) fn resized_to(&self, viewport: Viewport) -> bool {
        !same(self.viewport.width, viewport.width) || !same(self.viewport.height, viewport.height)
    }

    /// Whether `node`'s box may take the last update's layout: not when
    /// it was restyled and its style holds a calc handle, which compares
    /// by address (see `layout::keep`).
    pub(crate) fn may_keep_layout(&self, node: NodeId) -> bool {
        !self.restyled_nodes.contains(&node)
            || !self.styles.get(node).is_some_and(|style| {
                style
                    .iter()
                    .any(|(_, value)| matches!(value, vapors_css::value::Value::Calc(_)))
            })
    }
}

/// Whether two viewport numbers are the same: by bits, as
/// `KeptBoxes::rebuild` compares the scale, so a NaN equals itself and
/// does not make every update a fresh one.
fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

impl Document {
    /// Marks what a change to `node`'s attributes restyles: its
    /// subtree, its parent's when a sibling's style can depend on it,
    /// everything when `:has()` is used.
    pub(crate) fn mark_changed(&mut self, node: NodeId) {
        let features = self.sheets.features;
        if features.has {
            self.dirty.everything();
        } else if features.siblings.any() {
            self.dirty.subtree(self.parent(node).unwrap_or(node));
        } else {
            self.dirty.subtree(node);
        }
    }

    /// Marks what moving `child` out of `old` to `parent` redoes: `old`'s
    /// children, and, when `parent` is not under the root, nothing kept
    /// for the subtree stays: a refusal kept for a node no walk of the
    /// tree finds would refuse the next update as unmarked
    /// (`style_checks.rs`, `walked`).
    pub(crate) fn mark_moved_out(&mut self, old: NodeId, child: NodeId, parent: NodeId) {
        self.mark_children_changed(old, child, false);
        self.boxes.marks.mark_children(old);
        if !self.attached(parent) {
            self.forget_subtree(child, false);
        }
    }

    /// Marks what a change to the text node `node` redoes: its own
    /// check (right-to-left text, `check.rs`) and its parent's box.
    pub(crate) fn mark_text_changed(&mut self, node: NodeId) {
        self.checks.marked.insert(node);
        if let Some(parent) = self.arena.get(node, "set_text").parent {
            self.boxes.marks.mark(parent);
        }
    }

    /// Marks what `flag` flipping on `node` restyles, as the sheets'
    /// selectors use it (`Cascade::restyle_scope_of_selectors`): a flag
    /// only on a subject compound restyles the element alone, and its
    /// children only if its own style changes, which covers what they
    /// inherit.
    pub(crate) fn mark_flag(&mut self, node: NodeId, flag: States) {
        let scope = self.sheets.restyle_scope(flag);
        if scope.whole_tree {
            self.dirty.everything();
        } else if scope.later_siblings {
            self.dirty.subtree(self.parent(node).unwrap_or(node));
        } else if scope.descendants {
            self.dirty.subtree(node);
        } else if scope.element {
            self.dirty.element(node);
        }
    }
}

impl Document {
    /// The computed style the last update kept for `node`, if it is an
    /// element in the document.
    #[must_use]
    pub fn computed_style(&self, node: NodeId) -> Option<&ComputedStyle> {
        // an id no longer held answers `None`, as it did before reserved ids
        if self.contains(node)
            && let crate::dom_keyed::instance::queries::Resolved::Reserved(descendant) =
                self.resolve(node, "computed_style")
        {
            return descendant.computed();
        }
        self.kept.as_ref()?.styles.get(node)
    }

    /// Drops every style, layout, text layout and paint kept between
    /// updates, so the next update works from scratch: for tests that compare an
    /// incremental update with a full one.
    #[doc(hidden)]
    pub fn forget_kept(&mut self) {
        self.kept = None;
        self.checks = crate::kept_checks::KeptChecks::default();
        self.boxes = crate::layout::KeptBoxes::default();
        self.texts = crate::layout::TextCache::default();
        self.painted = None;
        self.dirty.everything();
    }
}

#[cfg(test)]
#[path = "restyle_tests.rs"]
mod tests;
