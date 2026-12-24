//! The pair trim, on maps alone, with each
//! entry's bytes given.

use std::rc::Rc;

use super::{Kept, Trimmed, trim_pair};

const SIZE: usize = 100;

type Map = Kept<u32, Rc<()>>;

/// Keys `from..to` inserted, `SIZE` bytes each.
fn insert(map: &mut Map, keys: std::ops::Range<u32>) {
    for key in keys {
        map.insert(key, Rc::new(()), SIZE);
    }
}

/// Keys `from..to` inserted, each held by a clone the caller keeps.
fn insert_held(map: &mut Map, keys: std::ops::Range<u32>) -> Vec<Rc<()>> {
    keys.map(|key| {
        let value = Rc::new(());
        map.insert(key, Rc::clone(&value), SIZE);
        value
    })
    .collect()
}

/// Both maps start an update.
fn begin(first: &mut Map, second: &mut Map) {
    first.begin();
    second.begin();
}

/// A trim of the pair that links nothing.
fn trim(first: &mut Map, second: &mut Map, since: u64, target: usize) -> Trimmed {
    trim_pair(first, second, since, target, |_| None)
}

fn present(map: &Map, keys: std::ops::Range<u32>) -> usize {
    keys.filter(|key| map.entries.contains_key(key)).count()
}

#[test]
fn a_trim_drops_the_oldest_entries_of_either_map_first() {
    // Given: keys 0..10 in the first map at update 1, 10..20 in the second at update 2
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    insert(&mut first, 0..10);
    begin(&mut first, &mut second);
    insert(&mut second, 10..20);
    begin(&mut first, &mut second);

    // When: down to 500 bytes, from what update 3 did not ask for
    trim(&mut first, &mut second, 3, 500);

    // Then: the older map's entries all went, then half the younger's
    assert_eq!((present(&first, 0..10), present(&second, 10..20)), (0, 5));
}

#[test]
fn a_trim_frees_no_more_than_what_puts_the_pair_at_its_target() {
    // Given
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    insert(&mut first, 0..30);
    insert(&mut second, 30..60);
    begin(&mut first, &mut second);

    // When
    let trimmed = trim(&mut first, &mut second, 2, 4_000);

    // Then
    let expected = Trimmed {
        held: 0,
        before: 6_000,
        after: 4_000,
    };
    assert_eq!(trimmed, expected);
    assert_eq!(first.bytes() + second.bytes(), 4_000);
}

#[test]
fn held_entries_are_never_dropped_however_small_the_target() {
    // Given
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    let _held = insert_held(&mut first, 0..10);
    begin(&mut first, &mut second);

    // When
    let trimmed = trim(&mut first, &mut second, 2, 0);

    // Then
    assert_eq!((first.entries.len(), trimmed.held), (10, 1_000));
}

#[test]
fn entries_asked_at_or_after_since_stay_however_small_the_target() {
    // Given: keys asked at updates 1 and 2
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    insert(&mut first, 0..10);
    begin(&mut first, &mut second);
    insert(&mut second, 10..20);
    begin(&mut first, &mut second);

    // When: what update 2 and later asked for stays
    trim(&mut first, &mut second, 2, 0);

    // Then
    assert_eq!((first.entries.len(), second.entries.len()), (0, 10));
}

#[test]
fn a_held_entry_keeps_the_entry_it_links_in_the_other_map() {
    // Given: key 0 held in the first map, linked to key 7 in the second; key 8 unlinked
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    let _held = insert_held(&mut first, 0..1);
    insert(&mut second, 7..9);
    begin(&mut first, &mut second);
    begin(&mut first, &mut second);

    // When
    trim_pair(&mut first, &mut second, 3, 0, |_| Some(&7));

    // Then
    assert_eq!((present(&second, 7..8), present(&second, 8..9)), (1, 0));
}

#[test]
fn an_entry_kept_for_a_held_one_counts_as_held_once_and_not_against_the_target() {
    // Given: keys 0 and 1 held in the first map, both linked to key 7 in the second
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    let _held = insert_held(&mut first, 0..2);
    insert(&mut second, 7..8);
    begin(&mut first, &mut second);

    // When
    let trimmed = trim_pair(&mut first, &mut second, 2, 0, |_| Some(&7));

    // Then
    let expected = Trimmed {
        held: 300,
        before: 0,
        after: 0,
    };
    assert_eq!(trimmed, expected);
}

#[test]
fn a_held_entry_is_stamped_so_once_unheld_it_goes_after_older_entries() {
    // Given: key 0 held from update 1, keys 1..4 asked at update 2, and
    // key 0 still held at a trim at update 4, which stamps it as asked by
    // update 3 (the last update's paint may be what holds it)
    let (mut first, mut second) = (Map::default(), Map::default());
    begin(&mut first, &mut second);
    let held = insert_held(&mut first, 0..1);
    begin(&mut first, &mut second);
    insert(&mut first, 1..4);
    begin(&mut first, &mut second);
    begin(&mut first, &mut second);
    trim(&mut first, &mut second, 2, 10_000);

    // When: key 0 let go, then a trim at update 5 freeing 100 bytes
    drop(held);
    begin(&mut first, &mut second);
    trim(&mut first, &mut second, 5, 300);

    // Then: an entry asked at update 2 went, not key 0
    assert_eq!((present(&first, 0..1), present(&first, 1..4)), (1, 2));
}
