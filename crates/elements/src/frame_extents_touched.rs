//! Patching the extents index (`frame_extents.rs`) frame by frame, when
//! more steps are patched at once than it patches one by one (`REBUILD`):
//! each frame a patched step was in or now draws in is made again from
//! its other entries and the steps' new ones, and every other frame keeps
//! its entries. A framed lane gives each row a frame of its own
//! (`frames_lane.rs`), so rows put in or taken out remake their own
//! frames, not the page's. Refused, changing nothing, when those frames
//! hold more than half the short entries: the whole index is then made
//! afresh, as before.

use std::borrow::Cow;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{Entry, Extents, FrameIndex, entry};
use crate::drawn_steps::{draws, kind};
use crate::kept_box::KeptBox;
use crate::paint_labels::Label;
use crate::paint_order::Step;

impl Extents {
    /// `self` with `steps`, each with its label, made again as their parts
    /// in `boxes` now draw, by remaking the frames they touch; false, and
    /// `self` unchanged, when those frames hold over half the short entries.
    /// A step named twice (a scroll container's slot is patched again and
    /// for its thumbs, `paint_partial.rs` `patched_slots`) is made once.
    pub(super) fn frames_patched(
        &mut self,
        steps: &[(Label, Step)],
        boxes: &[Option<KeptBox>],
    ) -> bool {
        let steps = once_each(steps, self.at.len());
        let drawing = steps.iter().filter(|&&(_, step)| draws(boxes, step));
        let fresh: Vec<(usize, Entry)> = drawing
            .map(|&(label, step)| entry(label, step, boxes))
            .collect();
        let touched = self.touched(&steps, &fresh);
        if self.too_much(&touched) {
            return false;
        }
        let mut kept = self.taken_frames(&touched, &steps);
        for (frame, entry) in fresh {
            self.entered(frame, &entry);
            kept.entry(frame).or_default().push(entry);
        }
        for &frame in &touched {
            self.frame_made(frame, kept.remove(&frame).unwrap_or_default());
        }
        self.frames_rebuilt += touched.len();
        true
    }

    /// True when the `touched` frames hold over half the short entries, so
    /// making the whole index afresh costs about as much.
    fn too_much(&self, touched: &FxHashSet<usize>) -> bool {
        let short: usize = touched.iter().map(|&frame| self.short_in(frame)).sum();
        2 * short > self.short
    }

    /// The frames `steps`' entries are in, and those `fresh` draw in.
    fn touched(&self, steps: &[(Label, Step)], fresh: &[(usize, Entry)]) -> FxHashSet<usize> {
        let was = steps
            .iter()
            .filter_map(|&(_, step)| self.at_of(step).map(|(frame, ..)| frame));
        was.chain(fresh.iter().map(|&(frame, _)| frame)).collect()
    }

    /// The short entries frame `frame` holds.
    fn short_in(&self, frame: usize) -> usize {
        self.frames
            .get(&frame)
            .map_or(0, |index| index.entries.len())
    }

    /// The `touched` frames taken out, each with its entries but those of
    /// `steps`, which are counted out and their records cleared; a panic
    /// when a step's entry is not under its label (`labels_agree`) or a
    /// record has no entry.
    fn taken_frames(
        &mut self,
        touched: &FxHashSet<usize>,
        steps: &[(Label, Step)],
    ) -> FxHashMap<usize, Vec<Entry>> {
        let recorded: Vec<(Label, Step)> = steps
            .iter()
            .copied()
            .filter(|&(_, step)| self.at_mut(step).take().is_some())
            .collect();
        let labels = (recorded.iter())
            .map(|&(label, step)| ((step.index(), kind(step)), label))
            .collect();
        let mut kept = FxHashMap::default();
        let mut gone = 0;
        for &frame in touched {
            let Some(index) = self.frames.remove(&frame) else {
                continue;
            };
            self.blocks -= index.entries.block_count();
            let entries = index.entries.iter().copied().chain(index.tall);
            let (out, stay): (Vec<Entry>, Vec<Entry>) =
                entries.partition(|entry| self.at_of(entry.step).is_none());
            labels_agree(&out, &labels);
            for entry in &out {
                self.count_out(entry);
                self.span_out(frame, entry);
            }
            gone += out.len();
            kept.insert(frame, stay);
        }
        assert_eq!(
            gone,
            recorded.len(),
            "the extents index's touched frames hold {gone} entries of the {} patched steps it \
             records (the first {:?}): a record has no entry in its frame \
             (frame_extents_touched.rs); reproduce with `cargo xtask test`",
            recorded.len(),
            recorded.first()
        );
        kept
    }

    /// `entry`, in frame `frame`, counted in and noted where it is.
    fn entered(&mut self, frame: usize, entry: &Entry) {
        self.count_in(entry);
        self.span_in(frame, entry);
        *self.at_mut(entry.step) = Some((frame, entry.top, entry.tall()));
    }

    /// Frame `frame` made from `entries`, in any order; none when empty.
    fn frame_made(&mut self, frame: usize, entries: Vec<Entry>) {
        if entries.is_empty() {
            return;
        }
        let (mut tall, short): (Vec<Entry>, Vec<Entry>) =
            entries.into_iter().partition(Entry::tall);
        tall.sort_unstable_by_key(|entry| entry.label);
        let mut index = FrameIndex {
            tall,
            ..FrameIndex::default()
        };
        index.sorted(short);
        self.blocks += index.entries.block_count();
        self.frames.insert(frame, index);
    }
}

/// Panics, naming the step and both labels, when one of `out`, the
/// entries of patched steps, is not under the label its step is patched
/// under: `labels` holds those of the steps that had a record, by slot
/// and step kind. The entry's label was not moved with its step's, or
/// its record was lost.
fn labels_agree(out: &[Entry], labels: &FxHashMap<(usize, usize), Label>) {
    for entry in out {
        let patched = labels.get(&(entry.step.index(), kind(entry.step)));
        assert!(
            patched == Some(&entry.label),
            "the extents index's entry for {:?} is under label {}, and its step is patched \
             with a record under {patched:?}: a label was changed without its entry's, or a \
             record was lost (frame_extents_touched.rs); reproduce with `cargo xtask test`",
            entry.step,
            entry.label
        );
    }
}

/// `steps` with each step once, its first: a scroll container painted
/// again is named for its box and again for its thumbs. Told by a list
/// of the `slots` slots' steps seen, and `steps` itself when no step
/// repeats, as in a show of 750 rows (a set of their 27,007 labels and
/// a copy of the list were made to find that).
pub(super) fn once_each(steps: &[(Label, Step)], slots: usize) -> Cow<'_, [(Label, Step)]> {
    let mut seen = vec![[false; 3]; slots];
    let mut first = |step: Step| {
        let seen = seen.get_mut(step.index()).map(|slot| &mut slot[kind(step)]);
        // a step past the slots is refused where its record is taken
        // (`at_mut`), not here
        seen.is_none_or(|seen| !std::mem::replace(seen, true))
    };
    let Some(repeat) = steps.iter().position(|&(_, step)| !first(step)) else {
        return Cow::Borrowed(steps);
    };
    let mut once = steps[..repeat].to_vec();
    let rest = steps[repeat + 1..].iter().copied();
    once.extend(rest.filter(|&(_, step)| first(step)));
    Cow::Owned(once)
}
