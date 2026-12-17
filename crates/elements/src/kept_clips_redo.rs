//! Which boxes one descent of a re-clip redoes (`kept_clips.rs`): every
//! box below its start, or each box once in the update, noted in a set
//! of slots the caller keeps between updates.

use crate::slot_set::SlotSet;

/// Which boxes a descent redoes.
pub(super) enum Redo<'a> {
    /// Every box below the start, once.
    Every,
    /// Each box once per update, where its clip parent's inner changed;
    /// the boxes already redone.
    Changed(&'a mut SlotSet),
}

impl Redo<'_> {
    /// Whether `slot` is redone now: not yet redone this update.
    pub(super) fn first_visit(&mut self, slot: usize) -> bool {
        match self {
            Self::Every => true,
            Self::Changed(done) => done.insert(slot),
        }
    }
}
