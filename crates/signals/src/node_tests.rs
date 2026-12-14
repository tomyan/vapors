use super::Arena;

#[test]
fn removing_the_final_generation_retires_the_slot() {
    // Given: advance a live slot to the penultimate generation.
    let mut arena = Arena::default();
    let (index, first) = arena.insert("first");
    arena.slots[index as usize].generation = u32::MAX - 1;
    assert_eq!(arena.remove(index, u32::MAX - 1), Some("first"));
    assert_eq!(arena.insert("last"), (index, u32::MAX));

    // When
    assert_eq!(arena.remove(index, u32::MAX), Some("last"));
    let replacement = arena.insert("replacement");

    // Then
    assert_ne!(replacement.0, index);
    assert_eq!(arena.get(index, first), None);
    assert_eq!(arena.get(index, u32::MAX), None);
    assert_eq!(
        arena.get(replacement.0, replacement.1),
        Some(&"replacement")
    );
}
