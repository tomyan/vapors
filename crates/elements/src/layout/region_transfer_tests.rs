//! Member work the main tree's counts do not see, held to sums (lead
//! E678): with regions on, `UpdateCounts` reports fewer boxes built,
//! placed, painted and vacated than the same page with regions off,
//! because a region's members are not main-tree boxes. For each of those
//! four, the main tree's count plus the regions' own count of the member
//! operation equals the regions-off count, and the member count equals
//! the number expected from the page (2 roots a row, a label and its
//! text each). Work added to either side fails a sum. Where work is not
//! done at all (a narrowing's asks), `region_member_asks_tests.rs` holds
//! the saving to its expected number.
//!
//! The gui-bench pins that moved with regions cite these tests
//! (`crates/gui-bench-app/src/tests/`: `filter_work_tests.rs` SHOW,
//! `layout_work_tests.rs` NARROWED, `search_vacate.rs`).

use vapors_dom::{Dom, NodeId};

use super::row_tests::{FIX, VIEWPORT, cell, number_and_amount, page};
use crate::document::Document;
use crate::layout::lane_page::element;
use crate::layout::region::parity::{assert_as_off, drawn};

/// The members and runs a row holds: a label and its text in each of
/// its two cells.
const MEMBERS_A_ROW: usize = 4;

/// The page of `rows` rows with regions off and on, updated.
fn pages(rows: usize) -> [Document; 2] {
    [true, false].map(|regions_off| {
        let mut doc = page(rows, number_and_amount);
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        doc
    })
}

/// `change` made to both pages, each then updated.
fn changed(pages: &mut [Document; 2], change: impl Fn(&mut Document)) {
    for doc in pages {
        change(doc);
        doc.update(VIEWPORT).expect("updates");
    }
}

#[test]
fn rows_added_build_place_and_paint_their_members_and_each_sum_is_regions_offs() {
    // Given: 3 rows shown
    let mut pages = pages(3);

    // When: 2 more are added
    changed(&mut pages, |doc| {
        for at in 3..5 {
            let body = doc.body();
            let row = element(doc, body, "row", None);
            number_and_amount(doc, row, at);
        }
    });

    // Then: the guard builds each new member, the row program records
    // each, and its root's part paints each
    let [off, on] = &pages;
    assert_as_off(off, on, FIX);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );
    let added = 2 * MEMBERS_A_ROW;
    assert_eq!(
        (
            counts.guard_member_boxes,
            counts.row_members_recorded,
            counts.row_items_sized
        ),
        (added, added, added / 2),
        "{counts:?}; {FIX}"
    );
    assert_eq!(
        (counts.member_builds, counts.repeats, counts.copies),
        (0, 0, 0),
        "{counts:?}; {FIX}"
    );
    assert_eq!(
        [
            raw_on.boxes_built + counts.guard_member_boxes,
            raw_on.boxes_placed + counts.row_members_recorded,
            raw_on.boxes_painted + on.painted().expect("painted").members_drawn,
        ],
        [
            raw_off.boxes_built,
            raw_off.boxes_placed,
            raw_off.boxes_painted
        ],
        "built, placed, painted: on {raw_on:?}; off {raw_off:?}; {counts:?}; {FIX}"
    );
    assert_eq!(raw_on.scene_items_built, raw_off.scene_items_built, "{FIX}");
}

#[test]
fn a_first_paint_paints_each_member_once() {
    // Given / When
    let [off, on] = pages(5);

    // Then
    let painted = on.painted().expect("painted").members_drawn;
    assert_eq!(painted, 5 * MEMBERS_A_ROW, "{FIX}");
    assert_eq!(
        on.update_counts().boxes_painted + painted,
        off.update_counts().boxes_painted,
        "{FIX}"
    );
}

#[test]
fn rows_removed_together_forget_their_members_and_the_sum_is_regions_offs_vacated() {
    // Given: 5 rows shown
    let mut pages = pages(5);

    // When: every row is removed in one update
    changed(&mut pages, |doc| {
        let body = doc.body();
        for row in doc.children(body) {
            doc.remove(row);
        }
    });

    // Then: no member box was held to vacate; each root's record, content
    // and shape went, counted by its members and runs
    let [off, on] = &pages;
    assert_as_off(off, on, FIX);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );
    assert_eq!(
        counts.members_forgotten,
        5 * MEMBERS_A_ROW,
        "{counts:?}; {FIX}"
    );
    assert_eq!(
        raw_on.boxes_vacated + counts.members_forgotten,
        raw_off.boxes_vacated,
        "on {raw_on:?}; off {raw_off:?}; {FIX}"
    );
    assert!(
        raw_off.boxes_vacated > 0,
        "the rows were not vacated in place: {raw_off:?}; {FIX}"
    );
    assert_eq!(
        (
            on.boxes.regions.records().count(),
            on.boxes.region_rows.len()
        ),
        (0, 0),
        "{FIX}"
    );
}

#[test]
fn rows_whose_numbers_measure_the_same_each_paint_their_own_string() {
    // Given / When: two rows whose numbers hold the same glyphs in
    // another order, so their labels measure the same
    let numbers = ["#1234", "#4321"];
    let rows = |doc: &mut Document, row: NodeId, at: usize| {
        cell(doc, row, "number", "label", &[numbers[at]]);
    };
    let [off, on] = [true, false].map(|regions_off| {
        let mut doc = page(2, rows);
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        doc
    });

    // Then: the two labels are the same size (to a rounding of the
    // glyphs' sum in another order), and each string is drawn
    // once, the first above the second
    assert_as_off(&off, &on, FIX);
    let body = on.body();
    let label_size = |row: NodeId| {
        let root = on.children(row)[0];
        let rects = on
            .region_member_rects(root)
            .expect("the number cell stands");
        (rects[0].1.width, rects[0].1.height)
    };
    let rows = on.children(body);
    let (first, second) = (label_size(rows[0]), label_size(rows[1]));
    assert!(
        (first.0 - second.0).abs() < 0.001 && (first.1 - second.1).abs() < 0.001,
        "{first:?} {second:?}; {FIX}"
    );
    let drawn = drawn(&on);
    let at = |string: &str| {
        let holds = |item: &&String| item.contains(&format!("{string:?}"));
        assert_eq!(
            drawn.iter().filter(holds).count(),
            1,
            "{string} in {drawn:?}; {FIX}"
        );
        drawn.iter().position(|item| holds(&item)).expect("counted")
    };
    assert!(at(numbers[0]) < at(numbers[1]), "{drawn:?}; {FIX}");
}
