//! The kept thumbs a splice puts back (`order_splice.rs`): a scroll
//! container's thumb paints just after the last box inside it
//! (`thumb_order.rs`), so a splice that puts boxes in after it, or frees
//! the box it followed, moves it. Each thumb the plan noted is taken out
//! and put in again just after the last box step inside its container
//! in the spliced steps, unlabelled like any step put in, so the labels
//! and the drawn steps follow (`kept_order_labelled.rs`) and the
//! container's thumb is painted again (`thumbs_again.rs`).

use std::ops::Range;

use crate::layout::LayoutBox;
use crate::paint_labels::Label;
use crate::paint_order::Step;

/// `steps` and `labels` with each thumb of `scrollers` moved just after
/// the last box step inside its container, the thumbs taken out added
/// to `removed`; and the runs of unlabelled positions after the moves.
/// A thumb with no box inside its container, or already in place,
/// stays. Linear in `steps` and `boxes`.
pub(crate) fn put_back(
    (steps, labels): (Vec<Step>, Vec<Label>),
    scrollers: &[usize],
    boxes: &[LayoutBox],
    removed: &mut Vec<(Label, Step)>,
) -> (Vec<Step>, Vec<Label>, Vec<Range<usize>>) {
    let moves = targets(&steps, scrollers, boxes);
    let (steps, labels) = moved((steps, labels), &moves, removed);
    let runs = unlabelled_runs(&labels);
    (steps, labels, runs)
}

/// Each thumb of `scrollers` that is not in place, with its position in
/// `steps` and the position of the last box step inside its container,
/// the walk's rule (`thumb_order.rs` `last_inside`), sorted by that
/// target; thumbs going to one place keep their order in `steps`.
fn targets(steps: &[Step], scrollers: &[usize], boxes: &[LayoutBox]) -> Vec<(usize, usize)> {
    let last = crate::thumb_order::last_inside(steps, &crate::thumb_order::parents(boxes));
    let mut found: Vec<(usize, usize)> = steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| match *step {
            Step::Thumb(scroller) if scrollers.contains(&scroller) => {
                last[scroller].map(|to| (at, to))
            }
            _ => None,
        })
        .filter(|&(at, to)| !in_place(steps, at, to))
        .collect();
    found.sort_by_key(|&(at, to)| (to, at));
    found
}

/// Whether the thumb at `at` already follows the step at `to`, with
/// only thumbs between.
fn in_place(steps: &[Step], at: usize, to: usize) -> bool {
    at > to && steps[to + 1..at].iter().all(|step| matches!(step, Step::Thumb(_)))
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
    let mut out = (Vec::with_capacity(steps.len()), Vec::with_capacity(steps.len()));
    let mut next = moves.iter().peekable();
    for (at, (&step, &label)) in steps.iter().zip(&labels).enumerate() {
        if moves.iter().any(|&(from, _)| from == at) {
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
