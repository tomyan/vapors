//! A hinted root that repeats an earlier root of the same build takes
//! its verdict with no guard build (`region_repeat.rs`): which roots
//! repeat, that a difference in anything the guard reads stops it, what
//! happens when the layout does not give a repeat the earlier root's
//! answers, and that a debug build catches an input left out.

use vapors_dom::{Dom, NodeId};

use super::row_tests::{FIX, VIEWPORT, cell, page};
use crate::document::Document;
use crate::layout::region::nested::NestedCounts;
use crate::layout::region::parity::assert_as_off;
use crate::layout::region::repeat::{Input, omitting};

/// A number cell and an amount cell, the same in every row.
fn same(doc: &mut Document, row: NodeId, _: usize) {
    cell(doc, row, "number", "label", &["#1000"]);
    cell(doc, row, "amount", "label", &["£7.00"]);
}

/// The page of `rows` rows with regions off and on after one update,
/// `prepare` run on each before it; the region counts with regions on.
fn laid_out(
    rows: usize,
    cells: impl Fn(&mut Document, NodeId, usize) + Copy,
    prepare: impl Fn(&mut Document),
) -> NestedCounts {
    let [off, on] = [true, false].map(|regions_off| {
        let mut doc = page(rows, cells);
        doc.boxes.regions_off = regions_off;
        prepare(&mut doc);
        doc.update(VIEWPORT).expect("updates");
        doc
    });
    assert_as_off(&off, &on, FIX);
    on.boxes.region_counts
}

#[test]
fn rows_of_the_same_cells_build_members_for_the_first_row_only() {
    // Given / When
    let counts = laid_out(6, same, |_| {});

    // Then: the first row's two cells are judged, two boxes each; the
    // five rows after repeat them (the debug rebuild check builds every
    // box again, and puts this update's builds back: `rebuild.rs`)
    assert_eq!(
        (
            counts.repeats,
            counts.guard_member_boxes,
            counts.member_builds
        ),
        (10, 4, 0),
        "{counts:?}; {FIX}"
    );
}

/// The second row's number cell with one thing changed; its amount cell
/// repeats the first row's, so one root repeats and no more.
fn one_repeat(
    cells: impl Fn(&mut Document, NodeId, usize) + Copy,
    prepare: impl Fn(&mut Document),
) {
    let counts = laid_out(2, cells, prepare);
    assert_eq!(
        (counts.repeats, counts.guard_member_boxes),
        (1, 6),
        "{counts:?}; {FIX}"
    );
}

#[test]
fn a_root_whose_text_differs_does_not_repeat() {
    one_repeat(
        |doc, row, at| {
            cell(doc, row, "number", "label", &[["#1000", "#1001"][at]]);
            cell(doc, row, "amount", "label", &["£7.00"]);
        },
        |_| {},
    );
}

#[test]
fn a_root_whose_members_style_differs_does_not_repeat() {
    one_repeat(
        |doc, row, at| {
            cell(doc, row, "number", ["label", "label top"][at], &["#1000"]);
            cell(doc, row, "amount", "label", &["£7.00"]);
        },
        |_| {},
    );
}

#[test]
fn a_root_whose_own_style_differs_does_not_repeat() {
    one_repeat(
        |doc, row, at| {
            cell(doc, row, ["number", "number top"][at], "label", &["#1000"]);
            cell(doc, row, "amount", "label", &["£7.00"]);
        },
        |_| {},
    );
}

#[test]
fn a_root_whose_member_has_another_attribute_does_not_repeat() {
    // Given / When
    let counts = laid_out(2, same, |doc| {
        let row = doc.children(doc.body())[1];
        let label = doc.children(doc.children(row)[0])[0];
        doc.set_attribute(label, "title", "the second");
    });

    // Then: it is judged, with a guard build, which is dropped when the
    // layout, which reads no title, gives it the first row's answers
    assert_eq!(
        (
            counts.repeats,
            counts.guard_member_boxes,
            counts.copies,
            counts.dropped_at_copy
        ),
        (1, 6, 2, 1),
        "{counts:?}; {FIX}"
    );
}

#[test]
fn a_root_with_another_child_does_not_repeat() {
    // the second row's number cell holds two labels: 4 member boxes
    let counts = laid_out(
        2,
        |doc, row, at| {
            cell(
                doc,
                row,
                "number",
                "label",
                &[&["#1000"][..], &["#1000", "b"]][at],
            );
            cell(doc, row, "amount", "label", &["£7.00"]);
        },
        |_| {},
    );
    assert_eq!(
        (counts.repeats, counts.guard_member_boxes),
        (1, 8),
        "{counts:?}; {FIX}"
    );
}

#[test]
fn a_repeat_the_layout_gives_no_copy_builds_its_members_then() {
    // Given / When: no root takes another's answers at layout
    let counts = laid_out(4, same, |doc| doc.boxes.region_reuse_off = true);

    // Then: the six repeats, with no guard build, are built at layout
    assert_eq!(
        (counts.repeats, counts.copies, counts.member_builds),
        (6, 0, 6),
        "{counts:?}; {FIX}"
    );
}

/// The second row given a class under which a label is padded, so its
/// cells, whose own subtrees read as the first row's, are no rows in the
/// form.
fn pad_the_second_rows_labels(doc: &mut Document) {
    let row = doc.children(doc.body())[1];
    doc.set_attribute(row, "class", "row second");
    doc.add_stylesheet("second.css", ".second .label { padding: 2px }")
        .expect("parses");
}

#[test]
fn a_root_whose_members_style_differs_by_an_ancestor_does_not_repeat() {
    // Given / When
    let counts = laid_out(2, same, pad_the_second_rows_labels);

    // Then
    assert_eq!(
        (counts.repeats, counts.guard_member_boxes),
        (0, 8),
        "{counts:?}; {FIX}"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "took the verdict of an earlier root")]
fn a_debug_build_catches_a_style_left_out_of_the_comparison() {
    // Given: with styles not compared, the second row's cells repeat the
    // first row's, which are rows in the form
    let _omitted = omitting(Input::Style);

    // When / Then: the guard, run on each repeat, answers otherwise
    laid_out(2, same, pad_the_second_rows_labels);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "took the verdict of an earlier root")]
fn a_debug_build_catches_a_text_left_out_of_the_comparison() {
    // Given: the second row's label holds only a space, which is no run,
    // so its cell is no row in the form; with texts not compared it
    // repeats the first row's cell
    let _omitted = omitting(Input::Text);

    // When / Then
    laid_out(
        2,
        |doc, row, at| {
            cell(doc, row, "number", "label", &[["#1000", " "][at]]);
        },
        |_| {},
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "took the verdict of an earlier root")]
fn a_debug_build_catches_an_elements_kind_left_out_of_the_comparison() {
    // Given: the second row's label is a compiler-marked baseline row,
    // which the row form refuses (`region_row_form.rs` `item_form`); its
    // style and text are the first's
    let _omitted = omitting(Input::Kind);

    // When / Then
    laid_out(2, same, mark_the_second_rows_label);
}

/// The second row's number label marked a baseline row by the compiler.
fn mark_the_second_rows_label(doc: &mut Document) {
    let row = doc.children(doc.body())[1];
    let label = doc.children(doc.children(row)[0])[0];
    let label = doc.arena.get_mut(label, "mark").element_mut();
    label.expect("an element").baseline_row_site = true;
}

/// One cell a row, of 16 labels with a text before each: a space in the
/// first row, which is no run, and `x` in the second, which is a run
/// each, so the second cell holds 32 boxes and the guard refuses it
/// (`lane.rs` `FRAMED_CHILDREN`).
fn sixteen_labels(doc: &mut Document, row: NodeId, at: usize) {
    let cell = cell(doc, row, "number", "label", &["a"; 16]);
    for label in doc.children(cell) {
        let between = doc.create_text([" ", "x"][at]);
        doc.insert_before(cell, between, Some(label));
    }
}

#[test]
fn a_root_whose_texts_make_more_boxes_does_not_repeat() {
    // Given / When
    let counts = laid_out(2, sixteen_labels, |_| {});

    // Then
    assert_eq!(counts.repeats, 0, "{counts:?}; {FIX}");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "took the verdict of an earlier root")]
fn a_debug_build_catches_a_text_that_adds_boxes_left_out_of_the_comparison() {
    // Given
    let _omitted = omitting(Input::Text);

    // When / Then: the first cell is admitted, the second refused
    laid_out(2, sixteen_labels, |_| {});
}

#[test]
fn a_root_whose_label_is_only_a_space_does_not_repeat() {
    // Given / When
    let counts = laid_out(
        2,
        |doc, row, at| {
            cell(doc, row, "number", "label", &[["#1000", " "][at]]);
        },
        |_| {},
    );

    // Then
    assert_eq!(counts.repeats, 0, "{counts:?}; {FIX}");
}

#[test]
fn a_root_whose_member_is_a_marked_baseline_row_does_not_repeat() {
    // Given / When
    let counts = laid_out(2, same, mark_the_second_rows_label);

    // Then: only the second row's amount cell repeats
    assert_eq!(counts.repeats, 1, "{counts:?}; {FIX}");
}
