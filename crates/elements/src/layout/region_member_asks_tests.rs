//! Where the layout asks of a region's members go (E663 b, lead E665):
//! `UpdateCounts::layout_calls` counts asks of the main tree's boxes,
//! which members are not, so a page of row regions reports fewer than
//! the same page with regions off. These tests hold what is done in
//! their place (the row program sizes each item once, counted by
//! `row_items_sized`) apart from what is not done at all (a later
//! update that asks a kept root again sizes nothing).

use super::row_tests::{FIX, VIEWPORT, number_and_amount, page};
use crate::document::Document;
use crate::layout::region::parity::assert_as_off;
use crate::update::Viewport;

const ROWS: usize = 6;

/// The page with regions off and on, after one update.
fn updated() -> [Document; 2] {
    [true, false].map(|regions_off| {
        let mut doc = page(ROWS, number_and_amount);
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        doc
    })
}

#[test]
fn a_first_layout_sizes_each_item_once_in_place_of_its_boxes_asks() {
    // Given / When: each root is evaluated (the cells differ)
    let [off, on] = updated();
    assert_as_off(&off, &on, FIX);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );

    // Then: transferred: one sizing an item (a label a cell), whatever
    // the number of asks; no member box is built for a nested tree
    assert_eq!(
        (
            counts.row_items_sized,
            counts.member_builds,
            counts.left_form
        ),
        (ROWS * 2, 0, 0),
        "{counts:?}; {FIX}"
    );
    // and the main tree asks at least a label and its text a cell less
    assert!(
        raw_off.layout_calls - raw_on.layout_calls >= ROWS * 4,
        "off {raw_off:?}; on {raw_on:?}; {FIX}"
    );
}

#[test]
fn a_narrowing_that_asks_kept_roots_again_sizes_no_item() {
    // Given
    let mut docs = updated();

    // When: narrowed past the amount cells, so each root is asked again
    let narrow = Viewport {
        width: 400.0,
        ..VIEWPORT
    };
    for doc in &mut docs {
        doc.update(narrow).expect("updates");
    }
    let [off, on] = docs;
    assert_as_off(&off, &on, FIX);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );

    // Then: each amount root is asked once and answered from its kept
    // shape; not done: no item is sized and no member box is built
    assert_eq!(
        (counts.evaluations, counts.unbuilt),
        (ROWS, ROWS),
        "{counts:?}; {FIX}"
    );
    assert_eq!(
        (
            counts.row_items_sized,
            counts.member_builds,
            counts.guard_member_boxes
        ),
        (0, 0, 0),
        "{counts:?}; {FIX}"
    );
    // so the 4 asks a row the main tree makes less (a label and its
    // text, twice) are work removed, not moved to the evaluator
    assert_eq!(
        raw_off.layout_calls - raw_on.layout_calls,
        ROWS * 4,
        "off {raw_off:?}; on {raw_on:?}; {FIX}"
    );
}
