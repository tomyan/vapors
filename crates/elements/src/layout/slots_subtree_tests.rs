use vapors_dom::NodeId;

use super::*;

/// How many slots the map holds: enough that its order is not ascending
/// (seen: without the sort in `Taken::unclaimed` the test below fails).
const HELD: usize = 64;

/// The key the box in `slot` held: a higher slot's key is the lower
/// node, so sorting by key is not sorting by slot.
fn key(slot: usize) -> Key {
    Key::Element(NodeId(1000 - slot as u64))
}

/// Slots 1 to `HELD` taken out, noted in `order` in a map with room for
/// `room` keys, and slots 90, 70 and 80 vacated, in that order.
fn taken(order: impl Iterator<Item = usize>, room: usize) -> Taken {
    let mut taken = Taken::default();
    taken.slots.reserve(room);
    for slot in order {
        taken.slots.insert(key(slot), slot);
    }
    taken.vacated = vec![(90, key(90)), (70, key(70)), (80, key(80))];
    taken
}

#[test]
fn the_freed_slots_come_in_one_order_whatever_the_maps_history() {
    // Given: the same slots and keys, noted ascending in a small map and
    // descending in a map with room for many more
    let ascending = taken(1..=HELD, 0);
    let descending = taken((1..=HELD).rev(), 4096);
    let held = |taken: &Taken| -> Vec<usize> { taken.slots.values().copied().collect() };
    assert_ne!(
        held(&ascending),
        held(&descending),
        "the two maps give their slots in one order: this test no longer has two histories"
    );

    // When
    let freed = |taken: &Taken| -> Vec<usize> {
        (taken.unclaimed().into_iter())
            .map(|(slot, _)| slot)
            .collect()
    };

    // Then: the taken in slot order, then the vacated as they were noted
    let expected: Vec<usize> = (1..=HELD).chain([90, 70, 80]).collect();
    assert_eq!(freed(&ascending), expected);
    assert_eq!(freed(&descending), expected);
}

#[test]
fn each_freed_slot_comes_with_the_key_it_held() {
    // When
    let freed = taken(1..=HELD, 0).unclaimed();

    // Then
    assert!(freed.iter().all(|&(slot, held)| held == key(slot)));
    assert_eq!(freed.len(), HELD + 3);
}
