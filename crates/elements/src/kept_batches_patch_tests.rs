//! Patching the kept batches (`kept_batches_patch.rs`): a step that
//! draws nothing is never shown, so the view is not asked about it; a
//! step that draws is asked and shown or counted as before.

use super::patch::asked;
use super::tests::{afresh, kept_batches, made, painted_again, part_of, quad_at};

#[test]
fn a_step_that_draws_nothing_is_not_asked_about_and_keeps_the_batches() {
    // Given: slot 1 paints nothing, and the batches are made
    let mut boxes = [part_of(&[quad_at(0.0)]), part_of(&[])];
    let (mut kept, mut steps) = kept_batches(&boxes);
    _ = kept.batches(steps.sources(&boxes));
    let before = asked();

    // When: it is painted again, still with nothing
    painted_again((&mut kept, &mut steps), &mut boxes, (1, part_of(&[])));

    // Then
    assert_eq!(asked() - before, 0, "steps asked about");
    assert!(kept.holds_batches());
    assert_eq!(made(&mut kept, &steps, &boxes), afresh(&boxes));
}

#[test]
fn a_shown_step_that_stops_drawing_is_taken_out_without_being_asked_about() {
    // Given: slot 1 shown
    let mut boxes = [part_of(&[quad_at(0.0)]), part_of(&[quad_at(50.0)])];
    let (mut kept, mut steps) = kept_batches(&boxes);
    _ = kept.batches(steps.sources(&boxes));
    let before = asked();

    // When: it paints nothing
    painted_again((&mut kept, &mut steps), &mut boxes, (1, part_of(&[])));

    // Then
    assert_eq!(asked() - before, 0, "steps asked about");
    assert_eq!(kept.shown().len(), 1);
    assert_eq!(made(&mut kept, &steps, &boxes), afresh(&boxes));
}

#[test]
fn a_step_that_starts_drawing_in_view_is_asked_about_and_shown() {
    // Given: slot 1 paints nothing
    let mut boxes = [part_of(&[quad_at(0.0)]), part_of(&[])];
    let (mut kept, mut steps) = kept_batches(&boxes);
    _ = kept.batches(steps.sources(&boxes));
    let before = asked();

    // When: it paints a quad in view
    let again = part_of(&[quad_at(50.0)]);
    painted_again((&mut kept, &mut steps), &mut boxes, (1, again));

    // Then
    assert_eq!(asked() - before, 1, "steps asked about");
    assert_eq!(kept.shown().len(), 2);
    assert_eq!(made(&mut kept, &steps, &boxes), afresh(&boxes));
}
