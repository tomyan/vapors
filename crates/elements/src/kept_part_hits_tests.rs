//! A part's hits taken from the painting a box was painted into
//! (`kept_part.rs` `Part::take`): the same hits in the same order, the
//! painting's own list left empty with its room for the next box.

use vapors_dom::NodeId;

use super::Part;
use crate::few::Few;
use crate::layout::BoxRect;
use crate::painting::Painting;

/// A hit of node `n`, `n` pixels down.
fn hit(n: u8) -> (NodeId, BoxRect) {
    let rect = BoxRect {
        x: 0.0,
        y: f32::from(n),
        width: 10.0,
        height: 10.0,
    };
    (NodeId(u64::from(n)), rect)
}

/// The hits of the part taken from `painting`.
fn taken(painting: &mut Painting) -> Vec<(NodeId, BoxRect)> {
    Part::take(painting).hits.iter().copied().collect()
}

#[test]
fn a_parts_hits_are_the_paintings_in_order_for_none_one_and_two() {
    for count in 0..3u8 {
        // Given
        let hits: Vec<_> = (1..=count).map(hit).collect();
        let mut painting = Painting::default();
        painting.hits.extend_from_slice(&hits);

        // When, Then
        assert_eq!(taken(&mut painting), hits, "{count} hits");
    }
}

#[test]
fn the_paintings_hit_list_is_left_empty_with_its_room() {
    // Given
    let mut painting = Painting::default();
    painting.hits.push(hit(1));

    // When
    _ = Part::take(&mut painting);

    // Then: the next box's hit needs no new list
    assert_eq!(painting.hits, [] as [(NodeId, BoxRect); 0]);
    assert!(painting.hits.capacity() >= 1, "the list's room is gone");
}

#[test]
fn the_next_box_gets_only_its_own_hit() {
    // Given: one box painted and taken
    let mut painting = Painting::default();
    painting.hits.push(hit(1));
    _ = Part::take(&mut painting);

    // When: the next is painted into the same painting
    painting.hits.push(hit(2));

    // Then
    assert_eq!(taken(&mut painting), [hit(2)]);
}

#[test]
fn one_hit_is_held_in_place_and_two_in_a_list() {
    // Given
    let (mut one, mut two) = (Painting::default(), Painting::default());
    one.hits.push(hit(1));
    two.hits.extend([hit(1), hit(2)]);

    // When, Then
    assert_eq!(Part::take(&mut one).hits, Few::One(hit(1)));
    assert_eq!(Part::take(&mut two).hits, Few::More(vec![hit(1), hit(2)]));
}
