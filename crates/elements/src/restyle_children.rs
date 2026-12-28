//! What a child inserted under or removed from a parent restyles
//! (splice.md (b2)): the inserted subtree (not a child moved under the
//! same parent that no reaching compound can match, `mark_moved_within`),
//! and among the siblings only those the sheets' sibling combinators and
//! positional pseudo-classes can reach from the change (`SiblingDeps`,
//! kept per sheet added) and can restyle: those that may match a
//! reaching compound (`SiblingKeys`).

use vapors_css::selector::Element as _;
use vapors_dom::NodeId;

use crate::css_element::ElementRef;
use crate::document::Document;
use crate::node_map::NodeSet;
use crate::style::SiblingDeps;

impl Document {
    /// Marks what `child` restyles: inserted under `parent` and already
    /// in place when `added`, else about to be removed from it and
    /// still in place.
    pub(crate) fn mark_children_changed(&mut self, parent: NodeId, child: NodeId, added: bool) {
        let features = self.sheets.features;
        if features.has {
            return self.dirty.everything();
        }
        if features.empty {
            return self.dirty.subtree(parent);
        }
        if added {
            self.dirty.subtree(child);
            // a moved child's old walks say nothing about its new siblings
            self.dirty.walked.forget(child);
        }
        // a text node moves no element among its siblings
        if self.arena.get(child, "restyle").element().is_some() {
            self.dirty.narrowed = true;
            let marked = self.mark_siblings(child, features.siblings);
            if !added {
                crate::restyle_removed_count::walked(marked);
            }
        }
    }

    /// Marks what `child`, just placed under `parent` from under `old`
    /// (`None` when it had no parent), restyles: a move under the same
    /// parent by `mark_moved_within`, any other insert by
    /// `mark_children_changed` (`mark_moved_out` marked the old place).
    pub(crate) fn mark_inserted(&mut self, old: Option<NodeId>, parent: NodeId, child: NodeId) {
        if old == Some(parent) {
            self.mark_moved_within(parent, child);
        } else {
            self.mark_children_changed(parent, child, true);
        }
    }

    /// Marks what `child`, moved to another place under the same
    /// `parent`, restyles. Its parent, ancestors, attributes, states and
    /// bindings are those its kept styles were computed from, or a write
    /// in this update changed them and marked what it restyles
    /// (`mark_changed`, `mark_flag`); only its siblings changed, so its
    /// subtree keeps its styles unless a reaching compound can match it.
    /// `:has()` and `:empty` sheets and a text node are marked as an
    /// insert, as is a child with no kept style: one under a detached
    /// parent, or before the first update.
    pub(crate) fn mark_moved_within(&mut self, parent: NodeId, child: NodeId) {
        let features = self.sheets.features;
        let element = self.arena.get(child, "restyle").element().is_some();
        if features.has || features.empty || !element || self.computed_style(child).is_none() {
            return self.mark_children_changed(parent, child, true);
        }
        // a moved child's old walks say nothing about its new siblings
        self.dirty.walked.forget(child);
        let reached = ElementRef::new(&self.arena, child);
        if features.siblings.any() && self.sheets.sibling_keys.may_restyle(&reached) {
            self.dirty.subtree(child);
        }
        self.dirty.narrowed = true;
        self.mark_siblings(child, features.siblings);
    }

    /// Marks the siblings of `child` that `deps` reaches and the sheets'
    /// `SiblingKeys` can restyle: each alone, or with its subtree when a
    /// use is in a group before the subject's.
    /// How many it marked.
    fn mark_siblings(&mut self, child: NodeId, deps: SiblingDeps) -> usize {
        let element = ElementRef::new(&self.arena, child);
        let keys = std::rc::Rc::clone(&self.sheets.sibling_keys);
        let mut marked = 0;
        for node in reached(element, deps, &mut self.dirty.walked) {
            // a sibling no reaching compound can match keeps its style
            if !keys.may_restyle(&ElementRef::new(&self.arena, node)) {
                continue;
            }
            marked += 1;
            if deps.descendants {
                self.dirty.subtree(node);
            } else {
                self.dirty.element(node);
            }
        }
        marked
    }
}

/// The siblings an every-later and an every-earlier walk reached this
/// update (`Dirty::walked`): a walk that meets one stops there, so the
/// marks of an update are bounded by the children and the changes, not
/// their product (entry 117, action 48).
#[derive(Default)]
pub(crate) struct Walked {
    later: NodeSet,
    earlier: NodeSet,
}

impl Walked {
    /// `node` was inserted, perhaps moved: a walk that meets it goes on.
    /// A guard no test can pin: the insert's own walk already covers
    /// what lies past the new place.
    fn forget(&mut self, node: NodeId) {
        self.later.remove(&node);
        self.earlier.remove(&node);
    }
}

/// The siblings of `element` that `deps` reaches, later then earlier.
fn reached(element: ElementRef<'_>, deps: SiblingDeps, walked: &mut Walked) -> Vec<NodeId> {
    let mut out = if deps.later {
        unwalked(element, ElementRef::next_sibling, &mut walked.later)
    } else {
        siblings(element, ElementRef::next_sibling, deps.next)
    };
    out.extend(if deps.earlier {
        unwalked(element, ElementRef::previous_sibling, &mut walked.earlier)
    } else {
        siblings(
            element,
            ElementRef::previous_sibling,
            usize::from(deps.previous),
        )
    });
    out
}

/// The element siblings of `from` in `step`'s direction up to the
/// first one already in `walked`, each added to it.
///
/// The stop holds by this invariant: every sibling past a node in
/// `walked`, in its direction, that the sheets' `SiblingKeys` may
/// restyle is marked this update. The keys change only with a sheet
/// added, which marks every element; a sibling whose class or id
/// changes after a walk skipped it is marked by that write
/// (`mark_changed`). The walk that
/// added the node went on to the end, or to a walked node past which
/// the same holds. A child inserted since, a moved one included, runs
/// its own walk from its new place under the same sheets (and is
/// dropped from `walked`, `Walked::forget`); it is marked with its
/// subtree unless it moved under the same parent and no reaching
/// compound can match it (`mark_moved_within`), so it is not a sibling
/// the keys may restyle. A removal leaves no unmarked sibling.
fn unwalked<'a>(
    from: ElementRef<'a>,
    step: fn(&ElementRef<'a>) -> Option<ElementRef<'a>>,
    walked: &mut NodeSet,
) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut next = step(&from);
    while let Some(sibling) = next.filter(|s| walked.insert(s.id)) {
        out.push(sibling.id);
        next = step(&sibling);
    }
    out
}

/// Up to `limit` element siblings of `from` in `step`'s direction.
fn siblings<'a>(
    from: ElementRef<'a>,
    step: fn(&ElementRef<'a>) -> Option<ElementRef<'a>>,
    limit: usize,
) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut next = step(&from);
    while let Some(sibling) = next.filter(|_| out.len() < limit) {
        out.push(sibling.id);
        next = step(&sibling);
    }
    out
}

#[cfg(test)]
#[path = "restyle_children_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "restyle_children_keyed_tests.rs"]
mod keyed_tests;

#[cfg(test)]
#[path = "restyle_moved_tests.rs"]
mod moved_tests;

#[cfg(test)]
#[path = "restyle_removed_runs_tests.rs"]
mod removed_runs_tests;

#[cfg(test)]
#[path = "restyle_removed_cleanup_tests.rs"]
mod removed_cleanup_tests;
