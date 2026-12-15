//! A patch told which steps drew before it (`DrawnSteps::patch`): a
//! step that drew nothing and draws nothing is neither put in nor taken
//! out, so it is not searched for; every other step is patched as
//! before. The telling is checked against the drawing steps.

use super::tests::kept;
use super::{DrawnSteps, searches};
use crate::kept_box::KeptBox;
use crate::paint_order::Step;

/// One box step a slot, in paint order by slot, drawing where `draws`
/// says; and the boxes.
fn drawn(draws: &[bool]) -> (DrawnSteps, Vec<Option<KeptBox>>) {
    let own = |&own: &bool| Some(kept(own, false, false));
    let boxes: Vec<Option<KeptBox>> = draws.iter().map(own).collect();
    let steps: Vec<Step> = (0..boxes.len()).map(Step::Box).collect();
    let labels = crate::paint_labels::afresh(steps.len());
    (DrawnSteps::of((&steps, &labels), &boxes), boxes)
}

/// The searches a patch of every slot makes on the steps of `before`,
/// which now draw as `after`, told truly which drew; the patched steps
/// are those made afresh.
fn patched(before: &[bool], after: &[bool]) -> usize {
    let slots: Vec<usize> = (0..before.len()).collect();
    patched_slots(before, after, &slots)
}

/// `patched`, for the `slots` named, in that order.
fn patched_slots(before: &[bool], after: &[bool], slots: &[usize]) -> usize {
    let (mut steps, _) = drawn(before);
    let (afresh, now) = drawn(after);
    let made = searches();
    let drew = |step: Step| before[step.index()];
    steps.patch(slots.iter().copied(), &now, drew);
    assert_eq!(steps, afresh);
    searches() - made
}

#[test]
fn a_step_that_drew_nothing_and_draws_nothing_is_not_searched_for() {
    // Given, When, Then: three slots, none drawing before or after
    assert_eq!(patched(&[false; 3], &[false; 3]), 0);
}

#[test]
fn a_step_that_starts_or_stops_drawing_or_draws_still_is_searched_for() {
    // Given, When, Then: slot 0 starts, 1 stops, 2 draws still, 3 never
    let before = [false, true, true, false];
    let after = [true, false, true, false];
    assert_eq!(patched(&before, &after), 3);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "is told not to have drawn and is among the drawing steps")]
fn a_drawing_step_told_not_to_have_drawn_is_refused() {
    // Given: slot 0 draws
    let (mut steps, boxes) = drawn(&[true]);

    // When: the patch is told it did not
    steps.patch(0..1, &boxes, |_| false);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "is told to have drawn and is not among the drawing steps")]
fn a_step_told_to_have_drawn_that_did_not_is_refused() {
    // Given: slot 0 draws nothing
    let (mut steps, boxes) = drawn(&[false]);

    // When: the patch is told it drew
    steps.patch(0..1, &boxes, |_| true);
}

#[test]
fn a_slot_named_twice_whose_step_is_put_in_is_visited_again_without_refusal() {
    // Given, When, Then: slot 1 starts drawing and is named twice, as a
    // scroll container is for its box and for its thumbs; at the second
    // visit it is among the drawing steps and is still told, truly,
    // that it did not draw before the patch
    assert_eq!(patched_slots(&[true, false], &[true, true], &[1, 0, 1]), 3);
}

#[test]
fn a_slot_named_twice_whose_step_is_taken_out_is_visited_again_without_refusal() {
    // Given, When, Then: slot 1 stops drawing and is named twice
    assert_eq!(patched_slots(&[true, true], &[true, false], &[1, 0, 1]), 3);
}

#[test]
fn a_slot_named_twice_that_never_draws_is_searched_for_at_neither_visit() {
    // Given, When, Then
    assert_eq!(patched_slots(&[true, false], &[true, false], &[1, 1]), 0);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "is left alone at a later visit in one patch and is among the drawing")]
fn a_drawing_step_left_alone_at_a_later_visit_is_refused() {
    // Given: slot 0 among the drawing steps. No patch reaches this (a
    // first visit takes out a step that draws nothing), so the check is
    // asked directly.
    let (steps, _) = drawn(&[true]);
    let label = steps.label_of(Step::Box(0)).expect("a labelled step");

    // When: a later visit leaves it alone
    steps.assert_told((label, Step::Box(0)), (false, false), true);
}
