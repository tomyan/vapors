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
    /// when an entry in these frames has no record, its step patched or
    /// not, or is not under the label its step is patched under
    /// (`unrecorded`), and when the entry a step of `steps` has a record
    /// of is in none of them (`unheld`). A record naming another of the
    /// `touched` frames than its entry's is not noticed.
    fn taken_frames(
        &mut self,
        touched: &FxHashSet<usize>,
        steps: &[(Label, Step)],
    ) -> FxHashMap<usize, Vec<Entry>> {
        // the label each step with a record is patched under, taken out
        // as its entry is found. An earlier form, with a list of the same
        // steps beside the map, cost about 0.34 million instructions of a
        // benchmark frame that shows 750 of 3,000 rows and 0.19 million of
        // one that hides them (read 2026-12-15, #727); this form's own
        // cost was not told apart from that
        let mut labels: FxHashMap<(usize, usize), Label> = (steps.iter())
            .filter(|&&(_, step)| self.at_mut(step).take().is_some())
            .map(|&(label, step)| (step_key(step), label))
            .collect();
        let mut kept = FxHashMap::default();
        for &frame in touched {
            let Some(index) = self.frames.remove(&frame) else {
                continue;
            };
            self.blocks -= index.entries.block_count();
            let entries = index.entries.iter().copied().chain(index.tall);
            let (out, stay): (Vec<Entry>, Vec<Entry>) =
                entries.partition(|entry| self.at_of(entry.step).is_none());
            for entry in &out {
                let patched = labels.remove(&step_key(entry.step));
                if patched != Some(entry.label) {
                    unrecorded(entry, patched);
                }
                self.count_out(entry);
                self.span_out(frame, entry);
            }
            kept.insert(frame, stay);
        }
        if !labels.is_empty() {
            unheld(steps, &labels);
        }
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

/// A step's slot and kind, which name it.
fn step_key(step: Step) -> (usize, usize) {
    (step.index(), kind(step))
}

/// Panics naming `entry`, found in a touched frame with its step's record
/// cleared or absent. `patched` is the label the step is patched under,
/// another than the entry's; or none, when no record is left to match the
/// entry: it was lost, whether or not the step is patched, or another
/// entry of the step was matched with it.
#[cold]
fn unrecorded(entry: &Entry, patched: Option<Label>) -> ! {
    let Entry { label, step, .. } = entry;
    if let Some(patched) = patched {
        panic!(
            "the extents index's entry for {step:?} is not under the label its step is patched \
             under: a label was changed without its entry's, or the step has two entries. The \
             entry's label is {label} and the step's {patched} (frame_extents_touched.rs); \
             reproduce with `cargo xtask test`"
        );
    }
    panic!(
        "the extents index holds an entry for {step:?} that no record tells of, under label \
         {label}: its record was lost, or the step has two entries (frame_extents_touched.rs); \
         reproduce with `cargo xtask test`"
    )
}

/// Panics naming the first of `steps` still in `labels`: it had a record,
/// and no entry of it was found.
#[cold]
fn unheld(steps: &[(Label, Step)], labels: &FxHashMap<(usize, usize), Label>) -> ! {
    let first = (steps.iter()).find(|&&(_, step)| labels.contains_key(&step_key(step)));
    let &(label, step) = first.expect("the labels are those of the patched steps");
    panic!(
        "the extents index records an entry for {step:?} that no touched frame holds: the entry \
         was taken out and its record left, the record names another frame than the entry's, or \
         no entry was made. It is patched under label {label}; steps in this state: {} \
         (frame_extents_touched.rs); reproduce with `cargo xtask test`",
        labels.len()
    )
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
