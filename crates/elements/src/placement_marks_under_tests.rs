//! `Under`: the marked slots placed in each slot, in the order marked.

use super::Under;

/// (placed in, marked) noted in this order, then settled.
fn settled(pairs: &[(usize, usize)]) -> Under {
    let mut under = Under::default();
    for &(up, slot) in pairs {
        under.note(up, slot);
    }
    under.settle();
    under
}

fn of(under: &Under, slot: usize) -> Vec<usize> {
    under.of(slot).collect()
}

#[test]
fn the_slots_marked_under_a_slot_come_in_the_order_marked_whatever_was_marked_between() {
    // Given: marks under slots 7, 2 and 5, interleaved, not in slot order
    let under = settled(&[(7, 30), (2, 11), (7, 9), (5, 40), (2, 3), (7, 31), (2, 12)]);

    // When, Then
    assert_eq!(of(&under, 7), [30, 9, 31]);
    assert_eq!(of(&under, 2), [11, 3, 12]);
    assert_eq!(of(&under, 5), [40]);
}

#[test]
fn a_slot_with_nothing_marked_under_it_has_none() {
    // Given
    let under = settled(&[(7, 30), (2, 11)]);

    // When, Then: below, between and above the slots that have some
    for slot in [0, 1, 3, 6, 8, usize::MAX] {
        assert_eq!(of(&under, slot), Vec::<usize>::new(), "slot {slot}");
    }
}

#[test]
fn no_marks_at_all_can_be_asked_about_without_settling() {
    // Given: what an update that places every slot holds
    let under = Under::default();

    // When, Then
    assert_eq!(of(&under, 0), Vec::<usize>::new());
}

#[test]
#[should_panic(expected = "before the marks were settled")]
fn asking_before_the_marks_are_settled_is_refused() {
    // Given
    let mut under = Under::default();
    under.note(2, 11);

    // When
    let _ = of(&under, 2);
}

#[test]
#[should_panic(expected = "before the marks were settled")]
fn a_mark_noted_after_settling_must_be_settled_again() {
    // Given
    let mut under = settled(&[(2, 11)]);
    under.note(1, 5);

    // When
    let _ = of(&under, 2);
}
