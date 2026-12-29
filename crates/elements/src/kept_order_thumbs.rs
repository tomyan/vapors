//! The kept thumbs a splice puts back (`order_splice.rs`): a scroll
//! container's thumb paints at its natural place or just after the last
//! box inside it, whichever is later (`thumb_order.rs`), so a splice
//! that puts boxes in after it, or frees the box it followed, can move
//! it. Each thumb the plan noted that moves is taken out and put in
//! again where the walk puts it in the spliced steps, unlabelled like
//! any step put in, so the labels and the drawn steps follow
//! (`kept_order_labelled.rs`) and the container's thumb is painted again
//! (`thumbs_again.rs`). Where that place is not known from the steps the
//! splice declines, and the order is walked.

use std::ops::Range;

use crate::layout::LayoutBox;
use crate::paint_labels::Label;
use crate::paint_order::{Stacking, Step};
use crate::splice_decline::SpliceDecline;
use crate::stacking::Stackings;

/// The steps and labels with the thumbs put back, and the runs of
/// unlabelled positions.
pub(crate) type PutBack = (Vec<Step>, Vec<Label>, Vec<Range<usize>>);

/// `steps` and `labels` with the thumb of each of the `noted` scroll
/// containers put where a walk puts it (`thumb_order.rs`), the thumbs
/// taken out added to `removed`; and the runs of unlabelled positions
/// after the moves. Declined, for the reason noted with the container,
/// where that place is not known from the steps: see [`target`].
/// O(steps + boxes + thumbs (log thumbs + depth)): each noted thumb that
/// moves back walks its ancestors once.
pub(crate) fn put_back(
    (steps, labels): (Vec<Step>, Vec<Label>),
    noted: &[(usize, SpliceDecline)],
    (boxes, stackings): (&[LayoutBox], &Stackings),
    removed: &mut Vec<(Label, Step)>,
) -> Result<PutBack, SpliceDecline> {
    let moves = targets(&steps, noted, (boxes, stackings))?;
    let (steps, labels) = moved((steps, labels), &moves, removed);
    let runs = unlabelled_runs(&labels);
    Ok((steps, labels, runs))
}

/// Each thumb of the `noted` containers that moves, with its position in `steps`
/// and the position of the step it goes after, sorted by that target;
/// thumbs going to one place keep their order in `steps`, as the walk's
/// stable sort keeps them.
fn targets(
    steps: &[Step],
    noted: &[(usize, SpliceDecline)],
    (boxes, stackings): (&[LayoutBox], &Stackings),
) -> Result<Vec<(usize, usize)>, SpliceDecline> {
    let parents = crate::thumb_order::parents(boxes);
    let last = crate::thumb_order::last_inside(steps, &parents);
    let mut reasons: Vec<Option<SpliceDecline>> = vec![None; boxes.len()];
    for &(scroller, reason) in noted.iter().rev() {
        reasons[scroller] = Some(reason);
    }
    let mut found = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let Step::Thumb(scroller) = *step else {
            continue;
        };
        let Some(reason) = reasons[scroller] else {
            continue;
        };
        let inside = last[scroller].map(|to| (to, steps[to].index()));
        let place = Place { at, inside };
        match target(steps, scroller, place, (&parents, stackings)) {
            Target::Stays => {}
            Target::After(to) => found.push((at, to)),
            Target::Unknown => return Err(reason),
        }
    }
    found.sort_by_key(|&(at, to)| (to, at));
    Ok(found)
}

/// A noted thumb at `at` in the steps, and the position and slot of the
/// last box inside its container, if any.
#[derive(Clone, Copy)]
struct Place {
    at: usize,
    inside: Option<(usize, usize)>,
}

/// Where the thumb of `scroller` goes, by the walk's rule: at its
/// natural place (the end of its context when it roots one; else just
/// after its own box and in-flow descendants) or just after the last box
/// inside it, whichever is later; `Unknown` when that place is not
/// known from the steps, which declines: when a
/// box inside paints after the thumb of a container rooting a context,
/// when no box is left inside (the natural place is not in the steps),
/// or when the last box inside paints below the flow.
fn target(
    steps: &[Step],
    scroller: usize,
    Place { at, inside }: Place,
    (parents, stackings): (&[Option<usize>], &Stackings),
) -> Target {
    let roots_context = stackings.get(scroller).roots_context();
    let Some((to, slot)) = inside else {
        return if roots_context {
            Target::Stays
        } else {
            Target::Unknown
        };
    };
    if to > at {
        // later than the kept thumb, which is at or after its natural place
        return if roots_context {
            Target::Unknown
        } else {
            Target::After(to)
        };
    }
    if roots_context || in_place(steps, at, to) {
        return Target::Stays;
    }
    let to = match painted_in(slot, scroller, (parents, stackings)) {
        Painted::Layer => to,
        Painted::Flow => after_inner_thumbs(steps, to, scroller, parents),
        Painted::Below => return Target::Unknown,
    };
    if in_place(steps, at, to) {
        Target::Stays
    } else {
        Target::After(to)
    }
}

/// Where a noted thumb goes.
enum Target {
    /// Where it is.
    Stays,
    /// Just after the step at this position.
    After(usize),
    /// Not known from the steps: the splice declines.
    Unknown,
}

/// How a box inside a scroll container that roots no context paints
/// against the container's natural place.
enum Painted {
    /// In a layer of the enclosing context: after the natural place.
    Layer,
    /// In the container's flow: its own box and in-flow descendants end
    /// the container's flow when it is the last box inside.
    Flow,
    /// In a layer below the flow (a negative z-index): before it.
    Below,
}

/// The position after `to`, the last box inside `scroller`, and the
/// thumbs right after it of the containers inside `scroller`: in flow,
/// those containers close after it (post-order), and the natural place
/// of `scroller`'s thumb follows them.
fn after_inner_thumbs(
    steps: &[Step],
    mut to: usize,
    scroller: usize,
    parents: &[Option<usize>],
) -> usize {
    while let Some(&Step::Thumb(inner)) = steps.get(to + 1) {
        if !inside(inner, scroller, parents) {
            break;
        }
        to += 1;
    }
    to
}

/// Whether `slot` is strictly inside `container`.
fn inside(slot: usize, container: usize, parents: &[Option<usize>]) -> bool {
    let mut above = parents[slot];
    while let Some(parent) = above {
        if parent == container {
            return true;
        }
        above = parents[parent];
    }
    false
}

/// Whether the thumb at `at` already follows the step at `to`, with
/// only thumbs between.
fn in_place(steps: &[Step], at: usize, to: usize) -> bool {
    steps[to + 1..at]
        .iter()
        .all(|step| matches!(step, Step::Thumb(_)))
}

/// How `slot`, inside `scroller` (which roots no context), paints: by
/// the outermost positioned box from `slot` up to below `scroller`,
/// which the enclosing context paints after its flow unless its z-index
/// is negative; in flow when there is none.
fn painted_in(
    slot: usize,
    scroller: usize,
    (parents, stackings): (&[Option<usize>], &Stackings),
) -> Painted {
    let mut outermost: Option<Stacking> = None;
    let mut at = Some(slot);
    while let Some(index) = at.filter(|&index| index != scroller) {
        let stacking = stackings.get(index);
        if stacking.positioned {
            outermost = Some(stacking);
        }
        at = parents[index];
    }
    match outermost {
        None => Painted::Flow,
        Some(stacking) if stacking.z.unwrap_or(0) >= 0 => Painted::Layer,
        Some(_) => Painted::Below,
    }
}

/// `steps` and `labels` with each of `moves`' thumbs taken out (into
/// `removed`, with its label) and put in, unlabelled, after its target.
fn moved(
    (steps, labels): (Vec<Step>, Vec<Label>),
    moves: &[(usize, usize)],
    removed: &mut Vec<(Label, Step)>,
) -> (Vec<Step>, Vec<Label>) {
    if moves.is_empty() {
        return (steps, labels);
    }
    let mut from: Vec<usize> = moves.iter().map(|&(from, _)| from).collect();
    from.sort_unstable();
    let mut out = (
        Vec::with_capacity(steps.len()),
        Vec::with_capacity(steps.len()),
    );
    let mut next = moves.iter().peekable();
    for (at, (&step, &label)) in steps.iter().zip(&labels).enumerate() {
        if from.binary_search(&at).is_ok() {
            removed.push((label, step));
        } else {
            out.0.push(step);
            out.1.push(label);
        }
        while let Some(&(from, _)) = next.next_if(|&&(_, to)| to == at) {
            out.0.push(steps[from]);
            out.1.push(0);
        }
    }
    debug_assert_eq!(
        out.0.len(),
        steps.len(),
        "a moved thumb's target is past the steps or out of order, so it was dropped: `moves` \
         must be sorted by target (kept_order_thumbs.rs); reproduce with `cargo xtask test`"
    );
    out
}

/// The maximal runs of positions whose label is 0, unlabelled: every
/// kept label is above 0 (`paint_labels.rs`).
fn unlabelled_runs(labels: &[Label]) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for (at, _) in labels.iter().enumerate().filter(|&(_, &label)| label == 0) {
        match runs.last_mut() {
            Some(run) if run.end == at => run.end += 1,
            _ => runs.push(at..at + 1),
        }
    }
    runs
}

#[cfg(test)]
#[path = "kept_order_thumbs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "kept_order_thumbs_walk_tests.rs"]
mod walk_tests;

#[cfg(test)]
#[path = "kept_order_thumbs_page_tests.rs"]
mod page_tests;
