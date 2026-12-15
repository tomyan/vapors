//! `Few` against a `Vec` collected from the same entries.

use super::Few;

#[test]
fn the_entries_read_as_a_list_of_them_whether_none_one_or_more() {
    for count in 0..5u32 {
        // Given
        let entries: Vec<u32> = (10..10 + count).collect();

        // When
        let few: Few<u32> = entries.iter().copied().collect();

        // Then
        assert_eq!(few.as_slice(), entries.as_slice(), "{count} entries");
    }
}

#[test]
fn none_and_one_are_held_in_place_and_more_in_a_list() {
    // Given, When
    let none: Few<u32> = std::iter::empty().collect();
    let one: Few<u32> = std::iter::once(7).collect();
    let two: Few<u32> = [7, 8].into_iter().collect();

    // Then
    assert_eq!(none, Few::None);
    assert_eq!(one, Few::One(7));
    assert_eq!(two, Few::More(vec![7, 8]));
}

#[test]
fn a_few_is_no_larger_than_a_list_and_its_tag() {
    // A part keeps two of these for every box; one entry held in place
    // must not cost more room than the list it replaces, beyond a tag.
    let list = std::mem::size_of::<Vec<(u64, u8)>>();
    assert!(std::mem::size_of::<Few<(u64, u8)>>() <= list + 8);
    assert!(std::mem::size_of::<Few<u64>>() <= list + 8);
}

#[test]
fn its_count_emptiness_and_entries_are_those_of_the_list() {
    for count in 0..4u32 {
        // Given
        let entries: Vec<u32> = (10..10 + count).collect();

        // When
        let few: Few<u32> = entries.iter().copied().collect();

        // Then
        assert_eq!(few.len(), entries.len(), "{count} entries");
        assert_eq!(few.is_empty(), entries.is_empty(), "{count} entries");
        assert_eq!(few.iter().copied().collect::<Vec<_>>(), entries);
    }
}

#[test]
fn the_first_entry_is_changed_in_place_whether_one_or_more() {
    for count in 0..4u32 {
        // Given
        let mut entries: Vec<u32> = (10..10 + count).collect();
        let mut few: Few<u32> = entries.iter().copied().collect();

        // When
        for first in [few.first_mut(), entries.first_mut()].into_iter().flatten() {
            *first += 100;
        }

        // Then
        assert_eq!(few.as_slice(), entries.as_slice(), "{count} entries");
    }
}
