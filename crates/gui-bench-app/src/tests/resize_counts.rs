//! The Overview through the sizes of gui-bench's resize storm (entry
//! 224, docs/plans/resize-keeps-styles.md): no dashboard style reads the
//! viewport, so a resize restyles no element and builds no box, and the
//! orders are where a dashboard first shown at that size has them. Each step
//! prints its whole `UpdateCounts` (`--no-capture` shows them), which is
//! the instrumented resize the entry asked for. A width change lays out
//! each order row, twice, and none of its cells while every cell fits its row
//! (slice 2 of the same plan).
#![allow(clippy::float_cmp)] // whole pixels, compared exactly
use super::support::{by_class, rect, with_rows};
use crate::app::{Mounted, mount};
use vapors_elements::{UpdateCounts, Viewport};

/// The storm's middle frame, then the height alone, then the width
/// alone up to the storm's end.
const STEPS: [(&str, f32, f32); 3] = [
    ("width and height", 929.0, 645.0),
    ("height only", 929.0, 800.0),
    ("width only", 1200.0, 800.0),
];

fn update_at(mounted: &Mounted, width: f32, height: f32) -> UpdateCounts {
    let viewport = Viewport {
        width,
        height,
        scale: 1.0,
    };
    let mut doc = mounted.document.borrow_mut();
    doc.update(viewport).expect("the dashboard lays out");
    doc.update_counts()
}

/// The boxes of the first and last order row and of the last row's
/// amount cell.
fn order_boxes(mounted: &Mounted) -> [super::support::Rect; 3] {
    let doc = mounted.document.borrow();
    let rows = by_class(&doc, "order-row");
    let amounts = by_class(&doc, "c-amount");
    let last = |nodes: &[vapors_dom::NodeId]| *nodes.last().expect("orders");
    [
        rect(&doc, rows[0]),
        rect(&doc, last(&rows)),
        rect(&doc, last(&amounts)),
    ]
}

/// A dashboard of `rows` orders whose first update is at `width` by
/// `height`: nothing in it was kept from another size.
fn first_shown_at(rows: usize, width: f32, height: f32) -> Mounted {
    let mounted = mount(rows);
    update_at(&mounted, width, height);
    mounted
}

/// Takes a dashboard of `rows` orders, first shown at the spec's
/// window, through [`STEPS`]: the counts of each step, printed.
fn storm(
    rows: usize,
    each: impl Fn(&Mounted, &str, f32, f32),
) -> Vec<(&'static str, UpdateCounts)> {
    let mounted = with_rows(rows);
    let mut seen = Vec::new();
    for (step, width, height) in STEPS {
        let counts = update_at(&mounted, width, height);
        eprintln!("resize_counts rows={rows} step={step:?} {width}x{height}: {counts:#?}");
        each(&mounted, step, width, height);
        seen.push((step, counts));
    }
    seen
}

fn assert_styles_and_boxes_kept(rows: usize, seen: &[(&str, UpdateCounts)]) {
    for (step, counts) in seen {
        assert_eq!(
            (counts.elements_restyled, counts.boxes_built),
            (0, 0),
            "{rows} rows, {step}: restyled and built, of {counts:#?}"
        );
    }
}

/// A dashboard of `rows` orders restyles and builds nothing at any
/// step, and has its orders where one first shown at that size does.
fn assert_kept_and_as_first_shown(rows: usize) {
    let seen = storm(rows, |mounted, step, width, height| {
        assert_eq!(
            order_boxes(mounted),
            order_boxes(&first_shown_at(rows, width, height)),
            "{rows} rows, {step}: the orders against a dashboard first shown at {width}x{height}"
        );
    });
    assert_styles_and_boxes_kept(rows, &seen);
}

// Two row counts, the same answer at each. Entry 224's counts at the
// benchmark's 3000 rows (docs/plans/resize-keeps-styles.md, 5.1) were
// printed by `storm(3000, ..)`, in 22 s; that is not kept as a test.
#[test]
fn a_resize_restyles_and_builds_nothing_at_30_rows() {
    assert_kept_and_as_first_shown(30);
}

#[test]
fn a_resize_restyles_and_builds_nothing_at_300_rows() {
    assert_kept_and_as_first_shown(300);
}

#[test]
fn a_row_follows_the_width_and_its_amount_cell_keeps_its_place() {
    // Given
    let mounted = with_rows(30);
    let before = order_boxes(&mounted);

    // When: 351 px narrower
    update_at(&mounted, 929.0, 800.0);

    // Then: the row's width follows; the cell, at a fixed `left`, does not move
    let after = order_boxes(&mounted);
    assert_eq!(after[0][2], before[0][2] - 351.0);
    assert_eq!(after[2], before[2]);
}

/// The boxes a dashboard of `rows` orders lays out when the window
/// becomes 1100 wide, after 1280 and 1200: every order row is 812 px
/// then, and its cells reach 720 px but for the amount's, which has a
/// px width. The change to 1200 asks each cell its max-content width.
fn laid_out_narrowing_to_1100(rows: usize) -> usize {
    let mounted = with_rows(rows);
    update_at(&mounted, 1200.0, 800.0);
    let counts = update_at(&mounted, 1100.0, 800.0);
    eprintln!("resize_counts rows={rows} 1200 to 1100 wide: {counts:#?}");
    assert_eq!(
        order_boxes(&mounted),
        order_boxes(&first_shown_at(rows, 1100.0, 800.0)),
        "{rows} rows: the orders against a dashboard first shown 1100 wide"
    );
    counts.boxes_laid_out
}

#[test]
fn a_width_change_lays_out_each_order_row_and_none_of_its_cells() {
    // Given, When
    let (few, many) = (
        laid_out_narrowing_to_1100(30),
        laid_out_narrowing_to_1100(300),
    );

    // Then: for each of the 270 rows more, the row's own box, twice:
    // the orders' lane answers its container's size query aside and
    // then lays out, each time asking every row (`lane_aside.rs`; the
    // plan's slice 4). None of its five cells or what is in them,
    // which made it 11 boxes a row (plan, 5.1).
    assert_eq!(many - few, 2 * 270, "{few} at 30 rows, {many} at 300");
}
