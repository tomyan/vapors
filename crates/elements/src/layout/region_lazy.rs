//! The region evaluator made at its first use in a layout (lead E680):
//! an update that asks no region root, as one with nothing changed,
//! makes none, and takes neither the kept shapes nor the guard builds.

use taffy::{BlockContext, LayoutInput, LayoutOutput};
use vapors_dom::NodeId;

use super::nested::NestedBoxes;
use crate::layout::region_eval::{RegionEval, RegionShared};

/// A [`NestedBoxes`] made by `make` when layout first calls it.
pub(crate) struct Lazy<'s, F> {
    made: Option<NestedBoxes<'s>>,
    make: Option<F>,
    /// What the evaluator's `reuses` answers, known without making it.
    reuses: bool,
}

impl<'s, F: FnOnce() -> NestedBoxes<'s>> Lazy<'s, F> {
    pub(crate) fn new(make: F, reuses: bool) -> Self {
        Self {
            made: None,
            make: Some(make),
            reuses,
        }
    }

    /// The evaluator, made now when it was not yet.
    pub(crate) fn made(&mut self) -> &mut NestedBoxes<'s> {
        let (pending, reuses) = (&mut self.make, self.reuses);
        self.made.get_or_insert_with(|| {
            let make = pending.take().expect("made once: `made` is set after");
            let evaluator = make();
            debug_assert_eq!(
                evaluator.reuse, reuses,
                "layout/region_lazy.rs: `reuses` given is not the evaluator's"
            );
            evaluator
        })
    }

    /// Whether layout used the evaluator.
    pub(crate) fn is_made(&self) -> bool {
        self.made.is_some()
    }

    /// The evaluator layout used, taken out in place: with none made
    /// nothing of the evaluator's size is moved (lead E683).
    ///
    /// # Panics
    /// When none was made (`is_made`).
    pub(crate) fn take_made(&mut self) -> NestedBoxes<'s> {
        self.made.take().expect("asked only after `is_made`")
    }
}

impl<'s, F: FnOnce() -> NestedBoxes<'s>> RegionEval for Lazy<'s, F> {
    fn lay_out(
        &mut self,
        root: (NodeId, usize),
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
        shared: RegionShared<'_>,
    ) -> LayoutOutput {
        self.made().lay_out(root, inputs, block, shared)
    }

    fn alike(&mut self, theirs: NodeId, ours: NodeId) -> bool {
        self.made().alike(theirs, ours)
    }

    fn reuses(&self) -> bool {
        self.reuses
    }

    fn lookup_hash(&mut self, root: NodeId) -> Option<u64> {
        self.made().lookup_hash(root)
    }

    fn copied(&mut self, theirs: NodeId, ours: (NodeId, usize)) {
        self.made().copied(theirs, ours);
    }
}
