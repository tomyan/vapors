//! The Overview through the sizes of gui-bench's resize storm (entry
//! 224, docs/plans/resize-keeps-styles.md): no dashboard style reads the
//! viewport, so a resize restyles no element and builds no box, and the
//! orders are where a dashboard first shown at that size has them. Each step
//! prints its whole `UpdateCounts` (`--no-capture` shows them), which is
//! the instrumented resize the entry asked for. The last test counts how
//! many times a width change asks each order row (entry 238).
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

/// The boxes each of [`STEPS`] builds: those of the order rows that
/// leave or enter the window as its height changes (E709, 2026-12-26:
/// a row no part of which shows is its own box alone, elements
/// `layout/row_defer.rs`). At 645 high 3 rows leave and none is built:
/// the rows expected on screen are read from where the last paint has
/// the scroller, which was 800 high, so the 3 are found gone only after
/// this update's layout and are asked about in the next. At 800 high
/// they are asked about, meet the window again, and are built with
/// their 8 boxes each: 14 before main's status-cell regions (#786), 12
/// before its customer-cell regions (#790), whose members (the pill and
/// its text; the avatar, the name and their two texts) are not boxes.
/// With #790's hints withdrawn it is 36 again, as before this repin.
/// 3, a box each, with compact rows selected by default (2026-12-31): the
/// same 3 rows meet the window again and are built as compact rows, the
/// root their one box, the rest held by their instance.
const BUILT: [usize; 3] = [0, 3, 0];

fn assert_styles_and_boxes_kept(rows: usize, seen: &[(&str, UpdateCounts)]) {
    for ((step, counts), built) in seen.iter().zip(BUILT) {
        assert_eq!(
            (counts.elements_restyled, counts.boxes_built),
            (0, built),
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
fn a_resize_restyles_nothing_and_builds_only_rows_crossing_the_window_at_30_rows() {
    assert_kept_and_as_first_shown(30);
}

#[test]
fn a_resize_restyles_nothing_and_builds_only_rows_crossing_the_window_at_300_rows() {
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

/// The counts of a dashboard of `rows` orders, first shown 1280 wide,
/// when the window becomes 1100 wide.
fn narrowed_to_1100(rows: usize) -> UpdateCounts {
    let mounted = with_rows(rows);
    let counts = update_at(&mounted, 1100.0, 800.0);
    eprintln!("resize_counts rows={rows} 1280 to 1100 wide: {counts:#?}");
    assert_eq!(
        order_boxes(&mounted),
        order_boxes(&first_shown_at(rows, 1100.0, 800.0)),
        "{rows} rows: the orders against a dashboard first shown 1100 wide"
    );
    counts
}

#[test]
fn a_width_change_asks_each_order_row_once() {
    // Given, When
    let (few, many) = (narrowed_to_1100(30), narrowed_to_1100(300));

    // Then: for each of the 270 rows more, the first of the content
    // column's two height queries of the orders card. The second is
    // answered from the first, and the card's layout takes the lane
    // the query filled: no order row reads the card's height. Each of
    // those rows is off screen and lays out 1 box, its own (E709,
    // 2026-12-26: elements layout/row_defer.rs), where it laid out 6.
    let asked = many.lane_children_asked - few.lane_children_asked;
    let laid_out = many.boxes_laid_out - few.boxes_laid_out;
    assert_eq!(
        (asked, laid_out),
        (270, 270),
        "{few:#?} at 30 rows, {many:#?} at 300"
    );
}
