use super::once_each;

/// `slots` once each, of `count` slots.
fn once(slots: &[usize], count: usize) -> Vec<usize> {
    once_each(slots.iter().copied(), count).collect()
}

#[test]
fn slots_named_once_are_given_in_the_order_named() {
    // Given, When, Then: not in slot order: nothing is sorted
    assert_eq!(once(&[5, 2, 9, 0], 10), [5, 2, 9, 0]);
}

#[test]
fn a_slot_named_again_is_given_where_it_is_first_named() {
    // Given: slot 2 three times and slot 7 twice, among others
    let slots = [7, 2, 2, 4, 7, 2, 0];

    // When, Then
    assert_eq!(once(&slots, 8), [7, 2, 4, 0]);
}

#[test]
fn every_slot_named_twice_is_given_once() {
    // Given: a rebuilt list and the same slots redone, as a show hands
    // the element maps
    let rebuilt = [3, 1, 2];
    let named: Vec<usize> = rebuilt.iter().chain(&rebuilt).copied().collect();

    // When, Then
    assert_eq!(once(&named, 4), rebuilt);
}

#[test]
fn no_slots_give_none() {
    assert_eq!(once(&[], 0), [0usize; 0]);
}

#[test]
#[should_panic(expected = "slot 4 is named among 4 slots")]
fn a_slot_past_the_count_is_refused() {
    // Given, When: the last slot is 3
    _ = once(&[1, 4], 4);
}
