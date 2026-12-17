use super::SlotSet;

#[test]
fn a_slot_inserted_twice_is_new_only_the_first_time() {
    // Given
    let mut set = SlotSet::default();

    // When
    let (first, again) = (set.insert(70), set.insert(70));

    // Then
    assert!(first && !again);
}

#[test]
fn drained_slots_come_out_once_each_in_ascending_order() {
    // Given: slots across several words, out of order, some repeated
    let mut set = SlotSet::default();
    for slot in [700, 3, 64, 63, 700, 0, 129, 3, 4000, 65] {
        set.insert(slot);
    }

    // When
    let mut out = Vec::new();
    set.drain_sorted(&mut out);

    // Then
    assert_eq!(out, [0, 3, 63, 64, 65, 129, 700, 4000]);
}

#[test]
fn a_set_is_empty_until_a_slot_is_inserted_and_again_once_drained() {
    // Given
    let mut set = SlotSet::default();
    let new = set.is_empty();

    // When
    set.insert(130);
    let holding = set.is_empty();
    set.drain_sorted(&mut Vec::new());

    // Then
    assert!(new && !holding && set.is_empty());
}

#[test]
fn a_set_cleared_or_drained_holds_nothing_and_takes_its_slots_again() {
    // Given: one set cleared and one drained
    let (mut cleared, mut drained) = (SlotSet::default(), SlotSet::default());
    for set in [&mut cleared, &mut drained] {
        set.insert(5);
        set.insert(200);
    }
    cleared.clear();
    drained.drain_sorted(&mut Vec::new());

    // When, Then: each slot is new again, and nothing else is held
    for set in [&mut cleared, &mut drained] {
        assert!(set.insert(200) && set.insert(5));
        let mut out = Vec::new();
        set.drain_sorted(&mut out);
        assert_eq!(out, [5, 200]);
    }
}
