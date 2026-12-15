//! The patched steps made once each (`frame_extents_touched.rs`
//! `once_each`): the first of a step named twice, the list itself when
//! none is.

use std::borrow::Cow;

use super::touched::once_each;
use crate::paint_order::Step;

#[test]
fn steps_named_once_are_the_list_itself() {
    // Given: two slots' steps, a slot's box and outline both among them
    let steps = [
        (10, Step::Box(0)),
        (20, Step::Box(1)),
        (30, Step::Outline(0)),
    ];

    // When
    let once = once_each(&steps, 2);

    // Then: no copy is made
    assert!(matches!(once, Cow::Borrowed(_)));
    assert_eq!(*once, steps);
}

#[test]
fn a_step_named_again_is_dropped_where_it_repeats_and_the_order_kept() {
    // Given: slot 1's box named three times and slot 0's thumb twice
    let (a, b, c) = ((10, Step::Box(1)), (20, Step::Thumb(0)), (30, Step::Box(0)));
    let steps = [a, b, a, c, b, a, (40, Step::Outline(1))];

    // When
    let once = once_each(&steps, 2);

    // Then
    assert_eq!(*once, [a, b, c, (40, Step::Outline(1))]);
}

#[test]
fn a_slots_three_steps_are_three_steps() {
    // Given: one slot's box, thumb and outline, and its box again
    let steps = [
        (10, Step::Box(0)),
        (20, Step::Thumb(0)),
        (30, Step::Outline(0)),
        (10, Step::Box(0)),
    ];

    // When
    let once = once_each(&steps, 1);

    // Then
    assert_eq!(*once, steps[..3]);
}
