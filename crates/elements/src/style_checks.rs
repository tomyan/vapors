//! The style phase's checks, redone only for the nodes changed since
//! the last update (`kept_checks`). When the kept checks say a node
//! refuses, a walk over the whole tree collects the refusals in
//! document order, and it must find one. Debug builds walk on every
//! update and assert the kept checks agree, so a missed mark fails the
//! tests that miss it.

use crate::node_map::NodeSet;

use vapors_dom::NodeId;

use crate::check::{check_tree, describe, elements, nodes};
use crate::document::Document;
use crate::error::ElementError;
use crate::kept_checks::KeptChecks;

impl Document {
    /// The nodes under the root to check again, each once: every one
    /// when nothing was checked yet or every box is marked; else the
    /// marked nodes and each added subtree, text nodes included. With
    /// them, the nodes gathered from the added subtrees (0 when every
    /// node is checked), for `UpdateCounts::added_nodes_gathered`.
    pub(crate) fn touched(&self) -> (Vec<NodeId>, usize) {
        if self.checks.all || self.boxes.marks.all {
            return (nodes(&self.arena, self.root()), 0);
        }
        let mut touched = self.marked();
        let added = self.added_subtrees();
        let gathered = added.len();
        touched.extend(added);
        touched.sort_by_key(|node| node.0);
        touched.dedup();
        (touched, gathered)
    }

    /// The box-marked and check-marked nodes still in the tree.
    fn marked(&self) -> Vec<NodeId> {
        let marked = self.boxes.marks.nodes();
        marked
            .chain(self.checks.marked.iter().copied())
            .filter(|&node| self.attached(node))
            .collect()
    }

    /// The elements among `touched`, and the elements restyled, each
    /// once.
    pub(crate) fn rechecked(&self, touched: Vec<NodeId>) -> Vec<NodeId> {
        let kept = self.kept.as_ref().expect("restyle keeps the styles");
        // `touched` holds attached nodes only; a restyled one may have
        // left the tree since
        let restyled = kept.restyled_nodes.iter().copied();
        let all: NodeSet = touched
            .into_iter()
            .chain(restyled.filter(|&node| self.attached(node)))
            .collect();
        let mut nodes: Vec<NodeId> = all
            .into_iter()
            .filter(|&node| self.is_element(node))
            .collect();
        nodes.sort_by_key(|node| node.0);
        nodes
    }

    fn is_element(&self, node: NodeId) -> bool {
        self.arena.contains(node) && self.arena.get(node, "rechecked").element().is_some()
    }

    /// Whether `node` is in the tree under the root.
    pub(crate) fn attached(&self, node: NodeId) -> bool {
        self.arena.contains(node) && self.top_of(node) == self.root()
    }

    /// The ancestor of `node` with no parent, or `node`.
    fn top_of(&self, node: NodeId) -> NodeId {
        let mut at = node;
        while let Some(parent) = self.parent(at) {
            at = parent;
        }
        at
    }

    /// Checks `nodes`' tags, attributes, text, listeners and `style`
    /// attributes again.
    pub(crate) fn recheck_tree(&mut self, nodes: &[NodeId]) {
        self.counts.nodes_checked = nodes.len();
        for &node in nodes {
            let answers = &mut self.check_answers;
            let refuses = answers.tree_refuses(&self.arena, node, &self.declared_events);
            KeptChecks::note(&mut self.checks.tree, node, refuses);
            let refuses = answers.style_refuses(&self.arena, node);
            KeptChecks::note(&mut self.checks.style_attribute, node, refuses);
        }
    }

    /// Checks the used styles and media of `nodes`, which is sorted, and
    /// of the svgs holding a shape among them again, and keeps their calcs.
    pub(crate) fn recheck_styled(&mut self, mut nodes: Vec<NodeId>, scale: f32) {
        self.mark_and_add_svgs(&mut nodes);
        for &node in &nodes {
            self.counts.elements_visited += 1;
            let refuses = !self.styled_refusals(&[node], scale).is_empty();
            KeptChecks::note(&mut self.checks.styled, node, refuses);
            let kept = self.kept.as_mut().expect("restyle keeps the styles");
            let arena = &self.arena;
            kept.calcs
                .set_kept(node, kept.styles.counted(node), || describe(arena, node));
        }
        #[cfg(debug_assertions)]
        self.assert_calcs_kept();
    }

    /// Marks the svgs among `nodes`, which is sorted, or holding a shape
    /// among them (`svg_checks::mark_shapes`), and adds to it those it
    /// does not hold: an svg's own checks read its shapes' paint.
    // Out of line for the sake of `Document::styled`, its caller's caller.
    // Inlined there, this does almost nothing on a page with no svg, but
    // the compiler then gave the sweep of the shared styles there
    // (`style/share.rs`) other registers, one more load per entry: +1.0%
    // instructions in the microbench's unchanged scenario, against 1.0%
    // under main out of line (2026-12-20). Drop the attribute once
    // `cargo xtask microbench` passes without it.
    #[inline(never)]
    fn mark_and_add_svgs(&self, nodes: &mut Vec<NodeId>) {
        debug_assert!(nodes.is_sorted_by_key(|node| node.0), "searched below");
        let used = &self.kept.as_ref().expect("restyle keeps the styles").used;
        let mut svgs = crate::svg_checks::svgs_of(&self.arena, nodes);
        crate::svg_checks::mark_shapes(&self.arena, &svgs, used, &self.shapes);
        svgs.retain(|svg| nodes.binary_search_by_key(&svg.0, |node| node.0).is_err());
        nodes.append(&mut svgs);
    }

    /// The refusals after styling of `nodes`: each one's used style, for
    /// an inline element mixed metrics, and a `monospace` the font system
    /// does not bind; then their media's.
    fn styled_refusals(&self, nodes: &[NodeId], scale: f32) -> Vec<ElementError> {
        let kept = self.kept.as_ref().expect("restyle keeps the styles");
        let mut errors = Vec::new();
        for &node in nodes {
            // most updates refuse nothing, and every styled element comes here
            if !kept.refused.is_empty() {
                errors.extend(kept.refused.get(&node).into_iter().flatten().cloned());
            }
            if kept.used.get(&node).is_some_and(|style| style.inline) {
                errors.extend(self.mixed_metrics(node, &kept.used, scale));
            }
            errors.extend(self.unbound_monospace(node, &kept.used));
        }
        errors.extend(crate::media_checks::refusals(
            self, nodes, &kept.used, scale,
        ));
        errors
    }

    /// The tree's refusals, in document order.
    pub(crate) fn tree_refusals(&self) -> Vec<ElementError> {
        let walk = || check_tree(&self.arena, self.root(), &self.declared_events);
        walked(&self.checks.tree, walk, "tree", |node| self.described(node))
    }

    /// The `style` attributes that do not parse, in document order.
    pub(crate) fn style_attribute_refusals(&self) -> Vec<ElementError> {
        let walk = || crate::check::style_attribute_refusals(&self.arena, self.root());
        let kept = &self.checks.style_attribute;
        walked(kept, walk, "style attribute", |node| self.described(node))
    }

    /// The refusals after styling, in document order.
    pub(crate) fn all_styled_refusals(&self, scale: f32) -> Vec<ElementError> {
        let walk = || self.styled_refusals(&elements(&self.arena, self.root()), scale);
        walked(&self.checks.styled, walk, "styled", |node| {
            self.described(node)
        })
    }

    fn described(&self, node: NodeId) -> String {
        describe(&self.arena, node)
    }

    /// Drops what is kept for `node` and its subtree, which leave the
    /// tree.
    pub(crate) fn forget_subtree(&mut self, node: NodeId, freed: bool) {
        // A removal comes through here for every node of its subtree.
        // The shapes are borrowed once for all of them, and a collection
        // that holds nothing is not looked in: most pages have no scene
        // anchor, no refusal and no shape.
        let mut shapes = self.shapes.borrow_mut();
        // a freed node's id is never live again, so its used entry can
        // wait for `reclaim`; a detached node's may be needed anew
        let hold_used = freed && self.arena.holds_freed();
        let list = self.arena.walk_under(node);
        for &node in &list {
            if freed && !self.hover_fill_sites.is_empty() {
                self.hover_fill_sites.remove(&node);
            }
            self.checks.forget(node);
            shapes.release(node);
            if let Some(kept) = self.kept.as_mut() {
                kept.styles.remove(node);
                if hold_used {
                    kept.used_forgotten.push(node);
                } else {
                    kept.used.remove(&node);
                }
                if !kept.scene.is_empty() {
                    kept.scene.remove(&node);
                }
                if !kept.refused.is_empty() {
                    kept.refused.remove(&node);
                }
                kept.calcs.forget(node);
            }
        }
        self.arena.put_back_walk(list);
    }

    #[cfg(debug_assertions)]
    fn assert_calcs_kept(&self) {
        let kept = self.kept.as_ref().expect("restyle keeps the styles");
        let mut fresh = crate::layout::Calcs::default();
        for node in elements(&self.arena, self.root()) {
            fresh.set(node, kept.styles.of(node), String::new);
        }
        assert_eq!(
            kept.calcs.owners(),
            fresh.owners(),
            "the kept calcs, or how many elements hold each, differ from the calcs of the kept styles: an element restyled or removed was not checked again, or an owner was counted twice (layout/calcs.rs, docs/plans/iu3.md PR 3a); reproduce with the failing test"
        );
    }
}

/// The refusals a walk over the tree finds, when the kept checks say
/// some node refuses, or always in a debug build, which panics when
/// the two disagree. A missed mark causes that; a release build, which
/// walks only when the kept checks say some element refuses, refuses
/// the update naming the element when the walk finds nothing.
fn walked(
    kept: &NodeSet,
    walk: impl FnOnce() -> Vec<ElementError>,
    checks: &str,
    describe: impl Fn(NodeId) -> String,
) -> Vec<ElementError> {
    if kept.is_empty() && !cfg!(debug_assertions) {
        return Vec::new();
    }
    let errors = walk();
    debug_assert_eq!(
        !kept.is_empty(),
        !errors.is_empty(),
        "the kept {checks} checks say {kept:?} refuse, a walk over the tree finds {errors:?}: a change was not marked (docs/plans/iu3.md, PR 3a); reproduce with the failing test"
    );
    match kept.iter().min_by_key(|node| node.0) {
        Some(&node) if errors.is_empty() => vec![unmarked(&describe(node), checks)],
        _ => errors,
    }
}

/// The refusal when the kept checks say `node` refuses and a walk over
/// the tree finds no refusal.
fn unmarked(node: &str, checks: &str) -> ElementError {
    ElementError::Unmarked(format!(
        "{node}: the kept {checks} checks say it refuses and a check of the whole tree finds nothing: a change was not marked (docs/plans/iu3.md, PR 3a); reproduce in a debug build, which checks every update and panics at the change"
    ))
}

#[cfg(test)]
#[path = "style_checks_tests.rs"]
mod tests;

#[path = "style_checks_added.rs"]
mod added;
