//! `Clips` compared and forged: the first slot at which two differ, for
//! the check of kept clips against fresh ones, and what tests use to
//! build clips. Moved out of `kept_clips.rs` for
//! its length; nothing here makes or redoes a clip.

#[cfg(test)]
use rustc_hash::FxHashMap;

use super::Clips;
use crate::clip::BoxClip;

impl Clips {
    /// Clips of slots with these `inner` clips in these frames, for
    /// tests.
    #[cfg(test)]
    pub(crate) fn with(inner: Vec<Option<crate::layout::BoxRect>>, frame: Vec<usize>) -> Self {
        Self {
            own: vec![None; inner.len()].into(),
            round: vec![None; inner.len()].into(),
            inner: inner
                .into_iter()
                .map(|clip| clip.map(BoxClip::square))
                .collect::<Vec<_>>()
                .into(),
            frame: frame.into(),
            refused: FxHashMap::default(),
            rounding: FxHashMap::default(),
            nested: FxHashMap::default(),
        }
    }

    /// Sets box `slot`'s frame, for tests of a broken frame chain.
    #[cfg(test)]
    pub(crate) fn set_frame(&mut self, slot: usize, frame: usize) {
        self.frame[slot] = frame;
    }

    /// The first slot whose clips differ from `other`'s, with both.
    pub(crate) fn first_differing(&self, other: &Self) -> Option<String> {
        let at = |clips: &Self, slot: usize| {
            let get = |clips: &[Option<BoxClip>]| clips.get(slot).copied();
            (
                get(&clips.own),
                get(&clips.inner),
                clips.frame.get(slot).copied(),
                clips.refused.get(&slot).copied(),
                clips.rounding.get(&slot).copied(),
                clips.nested.get(&slot).copied(),
                clips.round.get(slot).copied().flatten(),
            )
        };
        // the refusals, roundings and nested frames of slots past both lists' ends too
        let past = self.refused.keys().chain(other.refused.keys());
        let past = past
            .chain(self.rounding.keys())
            .chain(other.rounding.keys());
        let past = past.chain(self.nested.keys()).chain(other.nested.keys());
        let slots = past
            .map(|&slot| slot + 1)
            .fold(self.own.len().max(other.own.len()), usize::max);
        let slot = (0..slots).find(|&slot| at(self, slot) != at(other, slot))?;
        Some(format!(
            "clips at slot {slot}: kept (own, inner, frame, refused, rounding, nested, round) {:?}, fresh {:?}",
            at(self, slot),
            at(other, slot)
        ))
    }
}
