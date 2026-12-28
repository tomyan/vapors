//! What removed elements restyle among their siblings, marked once per
//! removed run from the siblings that survive beside it, not once per
//! removed element (`restyle_children.rs` marks every other change).
//!
//! `Dom::remove` records each removed element's element siblings as they
//! were then (`Dirty::removed`). The records are marked before an insert
//! or a move marks (`mark_children_changed`; a move within a parent
//! marks its move out first) and before the restyle reads the marks, so
//! between a record and its marking the only other change to the
//! children is the insert being placed, whose own walk then covers its
//! new place. A class or attribute write in between marks what it
//! restyles itself (`mark_changed`), whatever is recorded. A recorded
//! sibling still under the same parent then bounds a removed run: the
//! run's last removal, in any order, recorded both of the run's
//! survivors. From the survivor after a run, the later walk starts at it
//! and goes on as a removal's walk did; from the one before, the earlier
//! walk. A bounded reach marks the first `next` survivors after the run
//! and the one before: a survivor whose `next` previous siblings held a
//! removed element is among the first `next` survivors after that
//! element's run. A walk stops at a walked sibling as before
//! (`restyle_children.rs` `unwalked`): marking later is one more walk
//! under the same invariant.

use vapors_css::selector::Element as _;
use vapors_dom::NodeId;

use crate::css_element::ElementRef;
use crate::document::Document;
use crate::node_map::NodeSet;

use super::{earlier_from, later_from};

/// An element removed this update and its element siblings then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Removed {
    parent: NodeId,
    previous: Option<NodeId>,
    next: Option<NodeId>,
}

impl Document {
    /// Marks what `child`, about to be removed from `parent` and still in
    /// place, restyles: as `mark_children_changed` for `:has()` and
    /// `:empty` sheets, nothing among the siblings for a text node or
    /// under sheets that reach no sibling, else a record marked with its
    /// run (`mark_removed_runs`).
    pub(crate) fn mark_removed(&mut self, parent: NodeId, child: NodeId) {
        let features = self.sheets.features;
        if features.has {
            return self.dirty.everything();
        }
        if features.empty {
            return self.dirty.subtree(parent);
        }
        if self.arena.get(child, "restyle").element().is_none() {
            return;
        }
        self.dirty.narrowed = true;
        // no sibling combinator or positional pseudo-class: nothing to mark
        if !features.siblings.any() {
            return;
        }
        let element = ElementRef::new(&self.arena, child);
        let (previous, next) = (element.previous_sibling(), element.next_sibling());
        self.dirty.removed.push(Removed {
            parent,
            previous: previous.map(|sibling| sibling.id),
            next: next.map(|sibling| sibling.id),
        });
    }

    /// Marks, from each sibling that survives beside a removed run, what
    /// the run restyles, once per survivor and direction. Inline, as every
    /// insert and move asks and most find nothing recorded.
    #[inline]
    pub(crate) fn mark_removed_runs(&mut self) {
        if !self.dirty.removed.is_empty() {
            self.mark_recorded_runs();
        }
    }

    fn mark_recorded_runs(&mut self) {
        let removed = std::mem::take(&mut self.dirty.removed);
        let (mut after, mut before) = (NodeSet::default(), NodeSet::default());
        for record in removed {
            if let Some(next) = self.survivor(record.parent, record.next)
                && after.insert(next)
            {
                self.mark_from_survivor(next, Side::After);
            }
            if let Some(previous) = self.survivor(record.parent, record.previous)
                && before.insert(previous)
            {
                self.mark_from_survivor(previous, Side::Before);
            }
        }
    }

    /// `node`, when it is still a child of `parent`.
    fn survivor(&self, parent: NodeId, node: Option<NodeId>) -> Option<NodeId> {
        node.filter(|&node| self.arena.contains(node) && self.parent(node) == Some(parent))
    }

    /// Marks `survivor`, on `side` of a removed run, and the siblings
    /// past it away from the run, as far as the sheets reach.
    fn mark_from_survivor(&mut self, survivor: NodeId, side: Side) {
        let deps = self.sheets.features.siblings;
        let reaches = match side {
            Side::After => deps.later || deps.next > 0,
            Side::Before => deps.earlier || deps.previous,
        };
        if !reaches {
            return;
        }
        let first = Some(ElementRef::new(&self.arena, survivor));
        let nodes = match side {
            Side::After => later_from(first, deps, &mut self.dirty.walked),
            Side::Before => earlier_from(first, deps, &mut self.dirty.walked),
        };
        let marked = self.mark_reached(nodes, deps);
        super::removed_count::count_walk(marked);
    }
}

/// Which side of a removed run a survivor is on.
#[derive(Clone, Copy)]
enum Side {
    Before,
    After,
}
