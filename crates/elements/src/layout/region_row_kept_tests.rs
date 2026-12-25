//! The row program's kept shapes (`region_nested_row.rs`): a root whose
//! box was not built again is answered with no member box built, and its
//! record is left as it stands unless its items move; a root built again
//! is read again.

use std::rc::Rc;

use vapors_dom::{Dom, NodeId};

use super::row_tests::{FIX, VIEWPORT, cell, number_and_amount, page};
use crate::document::Document;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

/// The page with regions off and on, both updated at `width`.
fn pair(rows: usize, cells: impl Fn(&mut Document, NodeId, usize) + Copy) -> [Document; 2] {
    [true, false].map(|regions_off| {
        let mut doc = page(rows, cells);
        doc.boxes.regions_off = regions_off;
        doc
    })
}

fn update_both(docs: &mut [Document; 2], width: f32) {
    for doc in docs.iter_mut() {
        doc.update(Viewport { width, ..VIEWPORT }).expect("updates");
    }
    assert_as_off(&docs[0], &docs[1], &format!("{width} px wide; {FIX}"));
}

#[test]
fn a_page_too_narrow_for_a_cell_builds_no_member_box_and_leaves_the_records_standing() {
    // Given
    let mut docs = pair(6, number_and_amount);
    update_both(&mut docs, 600.0);
    let standing = Rc::clone(&docs[1].boxes.regions);

    // When: the amount cell, 120 px from 300, no longer fits the page,
    // so its width-free answer is not read back (`width_free.rs`) and
    // each is asked again; a page it fits asks none
    update_both(&mut docs, 400.0);

    // Then
    let counts = docs[1].boxes.region_counts;
    assert!(
        counts.evaluations >= 6,
        "the amount cells are asked again: {counts:?}; {FIX}"
    );
    assert_eq!(
        (counts.unbuilt, counts.programs, counts.member_builds),
        (counts.evaluations, counts.evaluations, 0),
        "every ask is answered from a kept shape: {counts:?}; {FIX}"
    );
    assert!(
        Rc::ptr_eq(&standing, &docs[1].boxes.regions),
        "no record was written again; {FIX}"
    );
}

#[test]
fn a_text_changed_under_a_root_is_read_again_and_kept_for_the_next_update() {
    // Given
    let mut docs = pair(3, number_and_amount);
    update_both(&mut docs, 600.0);

    // When: the first row's number changes, and the page narrows
    for doc in &mut docs {
        let row = doc.children(doc.body())[0];
        let label = doc.children(doc.children(row)[0])[0];
        let text = doc.children(label)[0];
        doc.set_text(text, "#a longer number");
    }
    update_both(&mut docs, 500.0);
    let edited = docs[1].boxes.region_counts;
    update_both(&mut docs, 400.0);

    // Then
    assert!(
        edited.programs > edited.unbuilt,
        "the edited root is read from its boxes: {edited:?}; {FIX}"
    );
    let counts = docs[1].boxes.region_counts;
    assert_eq!(
        (counts.unbuilt, counts.member_builds),
        (counts.evaluations, 0),
        "{counts:?}; {FIX}"
    );
    assert_eq!(docs[1].boxes.region_rows.len(), 6, "a shape a root; {FIX}");
}

#[test]
fn a_root_whose_width_follows_the_page_has_its_record_written_again() {
    // Given: a root grown by its flex parent, its text centred in it
    let cells = |doc: &mut Document, row: NodeId, at: usize| {
        let bar = crate::layout::lane_page::element(doc, row, "bar", None);
        cell(doc, bar, "grow", "label", &[&format!("centred {at}")]);
    };
    let mut docs = pair(2, cells);
    update_both(&mut docs, 600.0);
    let standing = Rc::clone(&docs[1].boxes.regions);

    // When / Then: the comparison with regions off holds at the new width
    update_both(&mut docs, 500.0);
    let counts = docs[1].boxes.region_counts;
    assert!(counts.programs >= 2, "{counts:?}; {FIX}");
    assert!(
        !Rc::ptr_eq(&standing, &docs[1].boxes.regions),
        "the items moved, so the records were written again; {FIX}"
    );
}

#[test]
fn a_removed_rows_shapes_are_dropped() {
    // Given
    let mut docs = pair(3, number_and_amount);
    update_both(&mut docs, 600.0);

    // When
    for doc in &mut docs {
        let row = doc.children(doc.body())[1];
        doc.remove(row);
    }
    update_both(&mut docs, 600.0);

    // Then
    assert_eq!(docs[1].boxes.region_rows.len(), 4, "{FIX}");
}

#[test]
fn one_update_answers_a_root_from_its_shape_and_a_new_root_by_a_copy() {
    // Given: one row laid out, its roots' shapes kept
    let same = |doc: &mut Document, row: NodeId, _: usize| {
        cell(doc, row, "number", "label", &["#1000"]);
        cell(doc, row, "amount", "label", &["£7.00"]);
    };
    let mut docs = pair(1, same);
    update_both(&mut docs, 600.0);

    // When: two more rows with the same cells are added and the page
    // narrows past the amount cell, whose root is asked again (a root is
    // looked up among those not asked since they were
    // built, layout/alike.rs, so the third row's take the second's)
    for doc in &mut docs {
        for at in 1..3 {
            let body = doc.body();
            let row = crate::layout::lane_page::element(doc, body, "row", None);
            same(doc, row, at);
        }
    }
    update_both(&mut docs, 400.0);

    // Then: the first row's roots are answered from their shapes while a
    // new row's roots take the answers of the row before (the comparison
    // with regions off, made by `update_both`, covers where each ends up)
    let counts = docs[1].boxes.region_counts;
    assert!(
        counts.unbuilt >= 1 && counts.dropped_at_copy >= 1,
        "{counts:?}; {FIX}"
    );
    assert_eq!(docs[1].boxes.regions.records().count(), 6, "{FIX}");
}

/// The widths of a page crossing the amount cell's right edge (420 px)
/// both ways, then back and forth beside it.
const ACROSS_THE_EDGE: [f32; 8] = [600.0, 400.0, 600.0, 425.0, 415.0, 425.0, 415.0, 700.0];

#[test]
fn a_page_resized_across_a_cells_edge_lays_out_as_with_regions_off_and_builds_no_member_box() {
    // Given
    let mut docs = pair(4, number_and_amount);
    let mut asked = 0;

    for (at, width) in ACROSS_THE_EDGE.into_iter().enumerate() {
        // When: `update_both` holds each page to the one with regions
        // off, and the debug checks hold each to a fresh layout and paint
        update_both(&mut docs, width);

        // Then
        let counts = docs[1].boxes.region_counts;
        if at > 0 {
            assert_eq!(
                (counts.unbuilt, counts.member_builds),
                (counts.evaluations, 0),
                "{width} px: {counts:?}; {FIX}"
            );
            asked += counts.evaluations;
        }
    }
    assert!(
        asked >= 4,
        "a cell that stops fitting is asked again; {FIX}"
    );
}

#[test]
fn a_freed_root_with_a_shape_and_no_record_loses_its_shape_round_after_round() {
    // Given
    let mut docs = pair(2, number_and_amount);
    update_both(&mut docs, 600.0);

    for round in 0..12 {
        // When: a row is added and laid out; its cells' records are
        // dropped, leaving each a shape with no record (as a root asked a
        // size and never laid out has); the row is removed
        for doc in &mut docs {
            let body = doc.body();
            let row = crate::layout::lane_page::element(doc, body, "row", None);
            number_and_amount(doc, row, 2 + round);
        }
        update_both(&mut docs, 600.0);
        for (at, doc) in docs.iter_mut().enumerate() {
            let row = doc.children(doc.body())[2];
            if at == 1 {
                for cell in doc.children(row) {
                    Rc::make_mut(&mut doc.boxes.regions).drop_record(cell);
                }
            }
            doc.remove(row);
        }
        update_both(&mut docs, 600.0);

        // Then
        assert_eq!(
            docs[1].boxes.region_rows.len(),
            4,
            "round {round}: a shape a standing root; {FIX}"
        );
    }
}
