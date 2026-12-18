//! A box given another's layout shares its record of how it was asked
//! (`seed`, `asked.rs` `Asks`) and holds the same ways, and a later ask
//! of one changes only its own record.

use taffy::NodeId;

use super::same::on_tree;
use super::{list_of, pill};
use crate::layout::asked::Asked;

/// The pills of rows 0 and 1 of 40 rows alike, by slot: the second took
/// the first's layout.
fn first_two_pills() -> (super::List, [usize; 2]) {
    let list = list_of(40, |doc, row, _| pill(doc, row, "pill", "Refunded"));
    let slots = [0, 1].map(|at| list.doc.boxes.slot_of(list.pills[at]).expect("a box"));
    (list, slots)
}

#[test]
fn a_box_alike_shares_the_record_of_the_box_it_took_its_layout_from() {
    // Given, When: 40 rows alike, the second taking the first's layout
    let (list, [first, second]) = first_two_pills();

    // Then: one record, of the ways the first was asked
    let boxes = &list.doc.boxes.placed.boxes;
    assert!(!boxes[first].asked.is_empty());
    assert!(boxes[second].asked.shares(&boxes[first].asked));
}

#[test]
fn a_new_way_asked_of_a_box_alike_is_recorded_for_it_alone() {
    // Given: the second pill sharing the first's record
    let (mut list, [first, second]) = first_two_pills();
    let boxes = &mut list.doc.boxes.placed.boxes;
    let before: Vec<Asked> = boxes[first].asked.to_vec();
    let mut other = before[0];
    other.in_block = !other.in_block;

    // When
    boxes[second].asked.push(other);

    // Then
    assert_eq!(boxes[first].asked.as_slice(), before);
    assert_eq!(boxes[second].asked.len(), before.len() + 1);
    assert!(!boxes[second].asked.shares(&boxes[first].asked));
}

#[test]
fn a_disowned_answer_of_a_box_alike_is_disowned_for_it_alone() {
    // Given: the second pill sharing the first's record
    let (mut list, [first, second]) = first_two_pills();
    let boxes = &mut list.doc.boxes.placed.boxes;
    let before: Vec<Asked> = boxes[first].asked.to_vec();
    assert!(before.iter().any(|way| way.answered.is_some()));

    // When
    for way in boxes[second].asked.make_mut() {
        way.answered = None;
    }

    // Then
    assert_eq!(boxes[first].asked.as_slice(), before);
}

#[test]
fn a_box_alike_asked_again_a_way_it_was_asked_keeps_the_shared_record() {
    // Given: the second pill sharing the first's record
    let (mut list, [first, second]) = first_two_pills();
    on_tree(&mut list.doc, |tree| {
        let way = tree.boxes[second].asked[0];

        // When
        tree.note_asked(NodeId::from(second), way);

        // Then
        assert!(tree.boxes[second].asked.shares(&tree.boxes[first].asked));
    });
}
