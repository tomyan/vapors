//! Where the work on a region's members goes (E663 b, lead E665): the
//! public counts (`UpdateCounts`) count boxes of the main tree, which
//! members are not, so a page with regions reports fewer boxes built,
//! placed and painted than the same page with regions off. These tests
//! hold the raw difference to the members' count, and say for each kind
//! of work whether it is done elsewhere (transferred: counted by the
//! evaluator's own counts) or not done.

use vapors_dom::NodeId;

use super::row_tests::{FIX, VIEWPORT, number_and_amount, page};
use crate::document::Document;
use crate::layout::region::parity::assert_as_off;

/// The page of `rows` rows with regions off and on, after one update.
fn first_update(rows: usize, cells: impl Fn(&mut Document, NodeId, usize) + Copy) -> [Document; 2] {
    [true, false].map(|regions_off| {
        let mut doc = page(rows, cells);
        doc.boxes.regions_off = regions_off;
        doc.update(VIEWPORT).expect("updates");
        doc
    })
}

/// The members and runs the standing records of `doc` hold: the boxes
/// the same page has more with regions off.
fn member_boxes(doc: &Document) -> usize {
    let regions = &doc.boxes.regions;
    let of = |record: &crate::layout::region::RegionRecord| {
        let runs = regions.content(record.root).expect("content").runs.len();
        record.members.len() + runs
    };
    regions.records().map(of).sum()
}

#[test]
fn rows_evaluated_build_their_members_for_the_guard_and_record_them_by_the_row_program() {
    // Given / When: 6 rows whose cells differ, so each root is evaluated
    let [off, on] = first_update(6, number_and_amount);
    assert_as_off(&off, &on, FIX);
    let members = member_boxes(&on);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );

    // Then: the raw counts differ by the members
    assert_eq!(members, 24, "a label and its text a cell; {FIX}");
    let raw = |of: fn(&crate::UpdateCounts) -> usize| of(&raw_off) - of(&raw_on);
    assert_eq!(
        [
            raw(|c| c.boxes_built),
            raw(|c| c.boxes_placed),
            raw(|c| c.boxes_painted)
        ],
        [members; 3],
        "off {raw_off:?}; on {raw_on:?}; {FIX}"
    );
    // transferred: the guard builds each member's box, the row program
    // places each in a record, and the root's part paints each
    assert_eq!(
        (
            counts.copies,
            counts.guard_member_boxes,
            counts.row_members_recorded
        ),
        (0, members, members),
        "{counts:?}; {FIX}"
    );
    assert_eq!(raw_on.scene_items_built, raw_off.scene_items_built, "{FIX}");
    // not done: no member box is built again for layout, and no member
    // box is asked for a layout
    assert_eq!(counts.member_builds, 0, "{counts:?}; {FIX}");
    assert!(
        raw_on.layout_calls < raw_off.layout_calls
            && raw_on.boxes_laid_out < raw_off.boxes_laid_out,
        "off {raw_off:?}; on {raw_on:?}; {FIX}"
    );
}

#[test]
fn rows_copied_build_no_member_after_the_first_row_and_record_none() {
    // Given / When: 6 rows of the same cells: later rows take the
    // answers of an earlier one
    let same = |doc: &mut Document, row: NodeId, _: usize| number_and_amount(doc, row, 0);
    let [off, on] = first_update(6, same);
    assert_as_off(&off, &on, FIX);
    let members = member_boxes(&on);
    let (raw_off, raw_on, counts) = (
        off.update_counts(),
        on.update_counts(),
        on.boxes.region_counts,
    );

    // Then: the raw difference is the same; the guard builds the first
    // row's members only, the rows after repeat it (`region_repeat.rs`)
    // and their members are not built at all; a copied root's record is
    // a copy, not written by the row program
    assert_eq!(raw_off.boxes_built - raw_on.boxes_built, members, "{FIX}");
    assert_eq!(
        (
            counts.guard_member_boxes,
            counts.repeats,
            counts.member_builds
        ),
        (4, 10, 0),
        "{counts:?}; {FIX}"
    );
    assert!(counts.copies > 0, "{counts:?}; {FIX}");
    assert_eq!(
        counts.row_members_recorded + counts.copies * 2,
        members,
        "a copied root's two members are not recorded by the program: {counts:?}; {FIX}"
    );
}
