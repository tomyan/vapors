//! The paint steps that draw something, in paint order (review v201),
//! each by its label (`paint_labels.rs`):
//! batching walks only these, so it reads neither the steps that paint
//! nothing nor their slots' kept paint. Made afresh when paint order is
//! walked again; else patched for the slots painted again or freed. A
//! debug build compares it with one made afresh (`kept_paint_check.rs`).
//! The drawing steps are kept in blocks (`blocks.rs`), so a step put
//! in or taken out moves at most a block's tail, not the page's.

use crate::blocks::{Blocks, IndexCounts};
use crate::kept_box::KeptBox;
use crate::kept_order_splice::SpliceEdits;
use crate::paint_labels::Label;
use crate::paint_order::Step;

/// Each slot's steps' labels in paint order (`paint_labels.rs`), and the
/// steps whose items are not empty, each with its label.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct DrawnSteps {
    /// By slot: the labels of its box, thumb and outline steps.
    labels: Vec<[Option<Label>; 3]>,
    /// The steps that draw, ordered by label.
    drawn: Blocks<(Label, Step)>,
}

impl DrawnSteps {
    /// The steps of `steps`, labelled `labels`, whose part in `boxes`
    /// holds items.
    pub(crate) fn of((steps, labels): (&[Step], &[Label]), boxes: &[Option<KeptBox>]) -> Self {
        let mut by_slot = vec![[None; 3]; boxes.len()];
        for (&label, &step) in labels.iter().zip(steps) {
            if let Some(slot) = by_slot.get_mut(step.index()) {
                slot[kind(step)] = Some(label);
            }
        }
        let labelled = labels.iter().copied().zip(steps.iter().copied());
        let drawn = labelled.filter(|&(_, step)| draws(boxes, step)).collect();
        Self {
            labels: by_slot,
            drawn: Blocks::from_sorted(drawn),
        }
    }

    /// `self` with the steps of each of `slots` put in or taken out as
    /// its part in `boxes` now holds items or not. `drew` tells which
    /// steps were among the drawing steps before this patch: a step that
    /// drew nothing and draws nothing is not searched for (19,504 of the
    /// 27,007 steps a show of 750 rows patches). A debug build checks
    /// what `drew` tells against the drawing steps at a step's first
    /// visit; a slot may be named twice, and at a later visit the step
    /// may have been put in or taken out by the first, so there it
    /// checks only that a step left alone is not among them.
    pub(crate) fn patch(
        &mut self,
        slots: impl Iterator<Item = usize>,
        boxes: &[Option<KeptBox>],
        drew: impl Fn(Step) -> bool,
    ) {
        #[cfg(debug_assertions)]
        let mut seen = vec![[false; 3]; self.labels.len()];
        for slot in slots {
            // the labels are copied out before the walk (`labels_of`), so
            // a step patched does not change what the walk gives
            for (label, step) in self.labels_of(slot) {
                let drew = drew(step);
                let patched = drew || draws(boxes, step);
                #[cfg(debug_assertions)]
                {
                    let again = std::mem::replace(&mut seen[slot][kind(step)], true);
                    self.assert_told((label, step), (drew, patched), again);
                }
                if patched {
                    self.patch_step(label, step, boxes);
                }
            }
        }
    }

    /// `self` following a splice's `edits` (`kept_order_labelled.rs`), for
    /// `slots` slots: the steps taken out gone, those relabelled under
    /// their new labels (in place: a relabel keeps the order), those put
    /// in labelled, to be put in as they draw by the patch for their
    /// slots that follows. O(the edits' steps, log the drawn steps).
    pub(crate) fn splice(&mut self, edits: &SpliceEdits, slots: usize) {
        self.labels.resize(slots, [None; 3]);
        for &(label, step) in &edits.removed {
            self.forget(label, step);
        }
        self.relabel(&edits.relabelled);
        for &(label, step) in &edits.inserted {
            self.labels[step.index()][kind(step)] = Some(label);
        }
    }

    /// Takes `step`, labelled `label`, out: its slot's label and, if it
    /// draws, its entry.
    fn forget(&mut self, label: Label, step: Step) {
        let held = &mut self.labels[step.index()][kind(step)];
        if *held == Some(label) {
            *held = None;
        }
        if let Ok(at) = self.drawn.binary_search_by(|&(at, _)| at.cmp(&label)) {
            self.drawn.remove(at);
        }
    }

    /// Each `(step, old, new)` of `relabelled` relabelled, in its slot and
    /// its entry: every entry found by its old label first, while they are
    /// in order, then given its new one (a relabel keeps the order, but
    /// one at a time would leave them out of order between).
    fn relabel(&mut self, relabelled: &[(Step, Label, Label)]) {
        let found: Vec<_> = relabelled
            .iter()
            .map(|&(_, old, _)| self.drawn.binary_search_by(|&(at, _)| at.cmp(&old)).ok())
            .collect();
        for (&(step, old, new), at) in relabelled.iter().zip(found) {
            let held = &mut self.labels[step.index()][kind(step)];
            assert_eq!(
                *held,
                Some(old),
                "{step:?} relabelled from {old} holds {held:?} (kept_order_labelled.rs)"
            );
            *held = Some(new);
            if let Some(at) = at {
                self.drawn.get_mut(at).expect("found").0 = new;
            }
        }
    }

    /// Checks what a patch is told of a step it visits: at its first
    /// visit (`again` false) what it is told must agree with the drawing
    /// steps (`assert_drew`); at a later visit in the same patch, where
    /// the first may have put it in or taken it out, a step left alone
    /// (`patched` false) must not be among them.
    #[cfg(debug_assertions)]
    fn assert_told(
        &self,
        (label, step): (Label, Step),
        (drew, patched): (bool, bool),
        again: bool,
    ) {
        if !again {
            self.assert_drew(label, step, drew);
            return;
        }
        let held = self.drawn.binary_search_by(|&(at, _)| at.cmp(&label));
        assert!(
            patched || held.is_err(),
            "{step:?} (label {label}) is left alone at a later visit in one patch and is among \
             the drawing steps: it would stay drawn with nothing to draw (drawn_steps.rs \
             `patch`); reproduce with `cargo xtask test`"
        );
    }

    /// Panics unless `step`, labelled `label`, is among the drawing steps
    /// exactly when it is told to have drawn (`drew`): what held before
    /// the patch.
    #[cfg(debug_assertions)]
    fn assert_drew(&self, label: Label, step: Step, drew: bool) {
        let held = self.drawn.binary_search_by(|&(at, _)| at.cmp(&label));
        let (told, is) = if drew { ("", "not ") } else { ("not ", "") };
        assert_eq!(
            held.is_ok(),
            drew,
            "{step:?} (label {label}) is told {told}to have drawn and is {is}among the drawing \
             steps: what tells the patch (the extents index's records, paint_partial_drawn.rs \
             drawn_updated) is out of step with the drawing steps; reproduce with \
             `cargo xtask test`"
        );
    }

    /// Puts in or takes out `step`, labelled `label`, as it draws or not.
    fn patch_step(&mut self, label: Label, step: Step, boxes: &[Option<KeptBox>]) {
        note_search();
        let found = self.drawn.binary_search_by(|&(at, _)| at.cmp(&label));
        match (found, draws(boxes, step)) {
            (Err(at), true) => _ = self.drawn.insert(at, (label, step)),
            (Ok(at), false) => _ = self.drawn.remove(at),
            _ => {}
        }
    }

    /// The entries the patches since the last take moved and the blocks
    /// held (`blocks.rs` `IndexCounts`), for `UpdateCounts`.
    pub(crate) fn take_counts(&mut self) -> IndexCounts {
        IndexCounts {
            moved: self.drawn.take_moved(),
            rebuilds: 0,
            frames_rebuilt: 0,
            afresh_many: 0,
            blocks: self.drawn.block_count(),
        }
    }

    /// The steps that draw, in paint order.
    pub(crate) fn steps(&self) -> impl Iterator<Item = Step> + '_ {
        self.drawn.iter().map(|&(_, step)| step)
    }

    /// The steps that draw, each with its label, in paint order.
    pub(crate) fn labelled(&self) -> impl Iterator<Item = (Label, Step)> + '_ {
        self.drawn.iter().copied()
    }

    /// The label of `step` in paint order, if it is in it.
    pub(crate) fn label_of(&self, step: Step) -> Option<Label> {
        self.labels.get(step.index())?[kind(step)]
    }

    /// Slot `slot`'s steps that are in paint order, each with its label,
    /// as they are now: the iterator holds a copy and borrows nothing.
    pub(crate) fn labels_of(&self, slot: usize) -> impl Iterator<Item = (Label, Step)> + use<> {
        let labels = self.labels.get(slot).copied().unwrap_or_default();
        let steps = labels.into_iter().zip(steps_of(slot));
        steps.filter_map(|(label, step)| Some((label?, step)))
    }
}

#[cfg(test)]
thread_local! {
    /// How many times this thread's patches searched the drawing steps.
    static SEARCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Notes a search of the drawing steps by a patch, for the test that a
/// step with nothing to put in or take out is not searched for.
fn note_search() {
    #[cfg(test)]
    SEARCHES.with(|searches| searches.set(searches.get() + 1));
}

/// How many times this thread's patches searched the drawing steps.
#[cfg(test)]
pub(crate) fn searches() -> usize {
    SEARCHES.with(std::cell::Cell::get)
}

/// True when `step`'s slot holds a kept paint whose items for `step`
/// are not empty.
pub(crate) fn draws(boxes: &[Option<KeptBox>], step: Step) -> bool {
    let kept = boxes.get(step.index()).and_then(Option::as_ref);
    kept.is_some_and(|kept| !kept.scene_of(step).items().is_empty())
}

/// The index of `step`'s kind in a slot's labels.
pub(crate) fn kind(step: Step) -> usize {
    match step {
        Step::Box(_) => 0,
        Step::Thumb(_) => 1,
        Step::Outline(_) => 2,
    }
}

/// Slot `slot`'s steps, in the order of [`kind`].
fn steps_of(slot: usize) -> [Step; 3] {
    [Step::Box(slot), Step::Thumb(slot), Step::Outline(slot)]
}

#[cfg(test)]
#[path = "drawn_steps_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "drawn_steps_drew_tests.rs"]
mod drew_tests;
