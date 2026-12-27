//! The E712 proof mode's probes (feature `e712-node-free`): what the
//! tests and the measurement runner read of node-free instances, and the
//! counts they take. None of it is reached in a build without the feature;
//! the counts, written on every layout, only with `e712-diag`.

use vapors_dom::NodeId;

use crate::document::Document;

impl Document {
    /// The live roots of node-free instances (the proof mode's rows).
    #[doc(hidden)]
    #[must_use]
    pub fn node_free_roots(&self) -> usize {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .count()
    }

    /// The layout runs a template row's program answered since the last
    /// call (`layout/tree_row_program.rs`).
    #[cfg(feature = "e712-diag")]
    #[doc(hidden)]
    #[must_use]
    pub fn e712_program_runs_taken() -> usize {
        PROGRAM_RUNS.with(|runs| runs.replace(0))
    }

    /// The kinds of ask the region evaluator met since the last call,
    /// counted (the proof mode's diagnosis).
    #[cfg(feature = "e712-diag")]
    #[doc(hidden)]
    #[must_use]
    pub fn e712_asks_taken() -> Vec<(String, usize)> {
        crate::layout::region::nested::PASS.with(|pass| pass.set(0));
        let asks = crate::layout::region::nested::ASKS
            .with(|asks| std::mem::take(&mut *asks.borrow_mut()));
        asks.into_iter().collect()
    }

    /// The reserved ids held now (E712 R1).
    #[doc(hidden)]
    #[must_use]
    pub fn reserved_slots(&self) -> usize {
        self.arena.reserved()
    }

    /// The reserved ids of the node-free instance rooted at `root`.
    #[doc(hidden)]
    #[must_use]
    pub fn reserved_ids(&self, root: NodeId) -> Vec<NodeId> {
        self.arena.get(root, "reserved_ids").reserved_ids().to_vec()
    }

    /// The bytes of one arena slot, and the slots in use and allocated.
    #[doc(hidden)]
    #[must_use]
    pub fn slot_bytes(&self) -> (usize, usize, usize) {
        self.arena.slot_bytes()
    }

    /// The nodes in the document, counted without walking it.
    #[doc(hidden)]
    #[must_use]
    pub fn live_nodes(&self) -> usize {
        self.arena.live()
    }

    /// The used style of template element `index` of the node-free
    /// instance rooted at `root`, as `Debug` shows it; `None` before it
    /// is styled or for a text node (the proof's tests).
    #[doc(hidden)]
    #[must_use]
    pub fn instance_used_debug(&self, root: NodeId, index: usize) -> Option<String> {
        let element = self.arena.get(root, "instance_used_debug").element()?;
        let used = element.instance.as_ref()?.styles.used(index)?;
        Some(format!("{used:?}"))
    }

    /// The used style of `node` as `Debug` shows it (the proof's tests).
    #[doc(hidden)]
    #[must_use]
    pub fn used_debug(&self, node: NodeId) -> Option<String> {
        let used = self.kept.as_ref()?.used.get(&node)?;
        Some(format!("{used:?}"))
    }

    /// The node-free roots in document order (the proof's tests).
    #[doc(hidden)]
    #[must_use]
    pub fn node_free_root_ids(&self) -> Vec<NodeId> {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .collect()
    }
}

#[cfg(feature = "e712-diag")]
thread_local! {
    /// Layout runs the program answered since last taken (the proof
    /// mode's check, `Document::e712_program_runs_taken`), counted by
    /// `layout/tree_row_program.rs`.
    pub(crate) static PROGRAM_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
