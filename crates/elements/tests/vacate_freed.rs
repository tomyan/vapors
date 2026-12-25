//! Removing rows whose nodes are freed vacates their boxes where they
//! were: none is moved out to be read again, as no box built in the same
//! update can have their keys. A row moved to another element is still in
//! the document, and its boxes are taken as before. Each case also
//! matches a full update.

use crate::support;

use support::element;
use support::narrow_list::{ROWS, VIEW, list, row};
use support::oracle::assert_matches_full;
use vapors_dom::Dom;

#[test]
fn removing_rows_vacates_their_boxes_and_takes_only_the_lists() {
    // Given
    let list = list(20, ROWS);

    // When: five rows removed, none beside another (as a filter hides
    // rows among kept ones), each freed with its cell and text. Removed
    // rows side by side decline the edit (`TextBeside`: a removed
    // neighbour is freed) and build the list shallow.
    {
        let mut doc = list.doc.borrow_mut();
        for &removed in list.rows[5..15].iter().step_by(2) {
            doc.remove(removed);
        }
    }
    let counts = list.update();

    // Then: the list edited in place, its own box taken, the rows' 15
    // boxes vacated
    assert_eq!(
        counts.children_edited, 1,
        "the list was not edited in place"
    );
    assert_eq!((counts.boxes_taken, counts.boxes_vacated), (1, 15));
    assert_matches_full(&list.doc, VIEW(), "five rows removed");
}

#[test]
fn a_row_moved_to_another_list_is_taken_not_vacated() {
    // Given: a second, empty list after the first, laid out
    let list = list(20, ROWS);
    let other = {
        let mut doc = list.doc.borrow_mut();
        let body = doc.body();
        element(&mut doc, body, "div", "list")
    };
    list.update();

    // When: row 15 moved into the other list. A move within one list is
    // declined as `Moved` and built shallow, its rows kept in place, so
    // only a move out of the list reaches a removed child still in the
    // document.
    list.doc.borrow_mut().append(other, list.rows[15]);
    let counts = list.update();

    // Then: both lists' boxes and the row's three taken, none vacated
    assert_eq!((counts.boxes_taken, counts.boxes_vacated), (5, 0));
    assert_matches_full(&list.doc, VIEW(), "a row moved to another list");
}

#[test]
fn a_row_moved_out_of_a_removed_wrapper_is_taken_and_lent() {
    // Given, When
    let (list, counts) = moved_out_of_a_freed_wrapper(false);

    // Then: the list edited in place; its box and inner's three taken,
    // the wrapper's one vacated, and inner's boxes lent
    assert_eq!(
        counts.children_edited, 1,
        "the list was not edited in place; {RERUN}"
    );
    assert_eq!(
        (counts.boxes_taken, counts.boxes_vacated),
        (4, 1),
        "{RERUN}"
    );
    assert_lent_and_full(&list, &counts);
}

#[test]
fn a_shallow_rebuild_keeps_a_live_row_moved_out_of_a_freed_wrapper() {
    // Given, When: a neighbouring row removed too, so the edit is declined
    let (list, counts) = moved_out_of_a_freed_wrapper(true);

    // Then: the list rebuilt shallow; its box and inner's three taken,
    // the wrapper's and the neighbour's three vacated, and inner's lent
    assert_eq!(
        counts.children_edit_decline,
        Some(vapors_elements::EditDecline::TextBeside),
        "the list was not rebuilt shallow; {RERUN}"
    );
    assert_eq!(
        (counts.boxes_taken, counts.boxes_vacated),
        (4, 4),
        "{RERUN}"
    );
    assert_lent_and_full(&list, &counts);
}

const RERUN: &str = "rerun `cargo nextest run -p vapors-elements vacate_freed`";

/// A wrapper in the list holding an inner row, laid out; then, in one
/// update, inner moved into a new row and the wrapper removed and freed
/// (its box still holds inner's), with the row after the wrapper
/// removed too when `remove_neighbour`.
fn moved_out_of_a_freed_wrapper(
    remove_neighbour: bool,
) -> (support::narrow_list::List, vapors_elements::UpdateCounts) {
    let list = list(20, ROWS);
    let (wrapper, inner) = {
        let mut doc = list.doc.borrow_mut();
        let wrapper = doc.create_element("div");
        doc.insert_before(list.parent, wrapper, Some(list.rows[3]));
        let inner = row(&mut doc, "inner");
        doc.append(wrapper, inner);
        (wrapper, inner)
    };
    list.update();
    {
        let mut doc = list.doc.borrow_mut();
        let fresh = row(&mut doc, "new");
        doc.insert_before(list.parent, fresh, Some(list.rows[6]));
        doc.append(fresh, inner);
        doc.remove(wrapper);
        if remove_neighbour {
            doc.remove(list.rows[3]);
        }
    }
    let counts = list.update();
    (list, counts)
}

fn assert_lent_and_full(list: &support::narrow_list::List, counts: &vapors_elements::UpdateCounts) {
    assert!(
        counts.boxes_lend_visited >= 3,
        "inner's three boxes were not lent: {} visited; {RERUN}",
        counts.boxes_lend_visited
    );
    assert_matches_full(&list.doc, VIEW(), "a row moved out of a removed wrapper");
}

#[test]
fn a_new_row_in_a_freed_rows_node_slot_is_built_fresh() {
    // Given
    let list = list(20, ROWS);

    // When: row 10 removed, then a new row made, whose element takes the
    // freed row's arena slot at the next generation, put in its place
    let (old, new) = {
        let mut doc = list.doc.borrow_mut();
        let old = list.rows[10];
        doc.remove(old);
        let new = row(&mut doc, "new");
        doc.insert_before(list.parent, new, Some(list.rows[11]));
        (old, new)
    };
    let counts = list.update();

    // Then: the ids share an index and differ; the old row's three boxes
    // vacated, the new row's three and the list's built
    assert_eq!(
        old.0 & 0xffff_ffff,
        new.0 & 0xffff_ffff,
        "the new row took another slot"
    );
    assert_ne!(old, new);
    assert_eq!((counts.boxes_vacated, counts.boxes_built), (3, 4));
    assert_matches_full(&list.doc, VIEW(), "a row replaced in its node slot");
}

#[test]
fn adjacent_removals_vacate_freed_boxes_during_a_shallow_rebuild() {
    // Given
    let list = list(20, ROWS);

    // When
    for &removed in &list.rows[5..10] {
        list.doc.borrow_mut().remove(removed);
    }
    let counts = list.update();

    // Then: the list rebuilt shallow, its box taken and the five rows'
    // fifteen vacated
    assert_eq!(
        counts.children_edit_decline,
        Some(vapors_elements::EditDecline::TextBeside),
        "the list was not rebuilt shallow; {RERUN}"
    );
    assert_eq!(
        (counts.boxes_taken, counts.boxes_vacated),
        (1, 15),
        "(taken, vacated) are not the list's box and the rows' fifteen; {RERUN}"
    );
    assert_matches_full(&list.doc, VIEW(), "five adjacent rows removed");
}

#[test]
fn a_new_row_in_a_freed_rows_node_slot_is_built_fresh_during_a_shallow_rebuild() {
    // Given
    let list = list(20, ROWS);

    // When: rows 9 and 10 removed (beside each other, so the edit is
    // declined), then a new row made, whose element takes a freed row's
    // arena slot at the next generation, put in their place
    let (freed, new) = {
        let mut doc = list.doc.borrow_mut();
        doc.remove(list.rows[9]);
        doc.remove(list.rows[10]);
        let new = row(&mut doc, "new");
        doc.insert_before(list.parent, new, Some(list.rows[11]));
        ([list.rows[9], list.rows[10]], new)
    };
    let counts = list.update();

    // Then: the list rebuilt shallow; the new row shares a freed row's
    // index; the two rows' six boxes vacated
    assert_eq!(
        counts.children_edit_decline,
        Some(vapors_elements::EditDecline::TextBeside),
        "the list was not rebuilt shallow; {RERUN}"
    );
    assert!(
        freed
            .iter()
            .any(|old| old.0 & 0xffff_ffff == new.0 & 0xffff_ffff && *old != new),
        "the new row took no freed row's arena slot; {RERUN}"
    );
    assert_eq!(
        counts.boxes_vacated, 6,
        "the two rows' boxes were not vacated; {RERUN}"
    );
    assert_matches_full(
        &list.doc,
        VIEW(),
        "a row replaced in its node slot, built shallow",
    );
}
