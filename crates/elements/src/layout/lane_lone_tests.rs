//! Which one-child block containers are laid out with no lane: those
//! under a lane of 32 or more children, within its scroll frame, that
//! hold none already.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::lane_decline::LaneDecline;
use crate::layout::lane_page::{VIEWPORT, element};

const CSS: &str = "body { margin: 0; } .row { height: 52px; } .holder { padding-top: 7px; } \
                   .leaf { height: 20px; } .tall { height: 30px; } \
                   .scroller { height: 40px; overflow-y: auto; }";

/// What a row holds besides a holder with a leaf.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    Plain,
    /// The holder is in a scroll container.
    Scrolling,
    /// The holder holds a second leaf.
    TwoLeaves,
}

/// A row under `parent`: a `holder` holding a `leaf`, as `kind`. The
/// leaf.
fn row(doc: &mut Document, parent: NodeId, kind: Row) -> NodeId {
    let row = element(doc, parent, "row", None);
    let outer = if kind == Row::Scrolling {
        element(doc, row, "scroller", None)
    } else {
        row
    };
    let holder = element(doc, outer, "holder", None);
    if kind == Row::TwoLeaves {
        element(doc, holder, "leaf", None);
    }
    element(doc, holder, "leaf", None)
}

struct Page {
    doc: Document,
    list: NodeId,
    leaves: Vec<NodeId>,
}

/// body holding a `before` section, a list of `rows` rows and an `after`
/// section, each section a block holding one holder; laid out once.
fn page(rows: usize, kind: Row) -> Page {
    styled(rows, kind, "")
}

/// `page`, with `css` after the page's own.
fn styled(rows: usize, kind: Row, css: &str) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let before = element(&mut doc, body, "before", None);
    element(&mut doc, before, "holder", None);
    let list = element(&mut doc, body, "list", None);
    let leaves = (0..rows).map(|_| row(&mut doc, list, kind)).collect();
    let after = element(&mut doc, body, "after", None);
    let holder = element(&mut doc, after, "holder", None);
    element(&mut doc, holder, "leaf", None);
    doc.add_stylesheet("page.css", &format!("{CSS} {css}"))
        .expect("parses");
    doc.update(VIEWPORT).expect("updates");
    Page { doc, list, leaves }
}

/// How many containers hold a lane.
fn lanes(doc: &Document) -> usize {
    let lanes = doc.boxes.placed.lanes.borrow();
    lanes.block.len() + lanes.flex.len()
}

/// The lanes outside the list's rows: body, the list, `before`, `after`
/// and `after`'s holder (`before`'s holder is empty, a leaf).
const AROUND: usize = 5;

#[test]
fn under_a_list_of_32_rows_a_one_child_container_holds_no_lane() {
    // Given, When: 32 rows, each a block holding a holder holding a leaf
    let page = page(32, Row::Plain);

    // Then: no row and no holder holds a lane; the containers before and
    // after the list, under no such lane, hold theirs. A container laid
    // out with no lane is not counted as declined
    assert_eq!(lanes(&page.doc), AROUND);
    let counts = page.doc.update_counts();
    assert_eq!((counts.lanes_declined, counts.lane_decline), (0, None));
}

#[test]
fn under_a_list_of_32_rows_a_container_of_two_children_holds_its_lane() {
    // Given, When: 32 rows, each row's holder holding two leaves
    let page = page(32, Row::TwoLeaves);

    // Then: each holder holds a lane; each row, of one child, holds none
    assert_eq!(lanes(&page.doc), AROUND + 32);
}

#[test]
fn under_a_list_of_31_rows_every_one_child_container_holds_its_lane() {
    // Given, When: one row fewer than a lane frames by its count
    let page = page(31, Row::Plain);

    // Then: each row and each holder holds a lane
    assert_eq!(lanes(&page.doc), AROUND + 2 * 31);
}

#[test]
fn under_a_scroll_container_in_a_row_a_one_child_container_holds_its_lane() {
    // Given, When: 32 rows, each holding a scroll container that holds a
    // holder
    let page = page(32, Row::Scrolling);

    // Then: the rows hold no lane; each scroll container and the holder
    // in its scroll frame hold theirs
    assert_eq!(lanes(&page.doc), AROUND + 2 * 32);
}

#[test]
fn a_container_holding_a_lane_keeps_it_when_the_list_grows_past_32_rows() {
    // Given: 31 rows, whose rows and holders hold lanes
    let mut page = page(31, Row::Plain);

    // When: two rows put in, and a leaf of an old row made taller, so
    // its holder and row are laid out again under 33 rows
    for _ in 0..2 {
        row(&mut page.doc, page.list, Row::Plain);
    }
    page.doc.set_attribute(page.leaves[3], "class", "leaf tall");
    page.doc.update(VIEWPORT).expect("updates");

    // Then: the old rows and holders hold their lanes and the new hold
    // none; the taller leaf is below `before`'s 7 px, three rows and
    // its holder's 7 px (the debug build also checks the layout and
    // placement against fresh ones)
    assert_eq!(lanes(&page.doc), AROUND + 2 * 31);
    let painted = page.doc.painted().expect("painted");
    let top = painted.border_box(page.leaves[3]).expect("a box").y;
    let exact = 7.0 + 3.0 * 52.0 + 7.0;
    assert!((top - exact).abs() < f32::EPSILON, "{top}");
}

#[test]
fn under_a_list_that_declines_at_its_answer_a_one_child_container_holds_no_lane() {
    // Given, When: 32 rows in a scrolling list whose first row ends
    // above its content box: its lane lays every row out, then declines
    // at its answer (`BeforeScrollOrigin`), and Taffy lays the list out,
    // asking each row as the lane did
    let before_origin = ".list { height: 40px; overflow: auto; padding: 2px; } \
                         .row { height: 20px; } .row:first-child { margin-top: -30px; }";
    let page = styled(32, Row::Plain, before_origin);

    // Then: the list holds no lane, and neither does any row or holder
    // under it, laid out while its lane was filling (case (a) of the
    // relaxed guard at `lone_child_skips_lane`)
    let counts = page.doc.update_counts();
    assert_eq!(counts.lane_decline, Some(LaneDecline::BeforeScrollOrigin));
    assert_eq!(lanes(&page.doc), AROUND - 1);
}

#[test]
fn under_a_column_that_shrinks_its_rows_each_row_is_asked_again_and_holds_its_lane() {
    // Given, When: 32 rows in a flex column shorter than its rows, which
    // can shrink: its lane declines at its answer (`Shrinks`), and Taffy
    // lays the column out, asking each row at its shrunken height
    let shrinking = ".list { display: flex; flex-direction: column; height: 20px; } \
                     .row { height: 30px; overflow: hidden; }";
    let page = styled(32, Row::Plain, shrinking);

    // Then: the column holds no lane; each row, laid out again with no
    // lane filling above it, and each holder hold theirs
    let counts = page.doc.update_counts();
    assert_eq!(counts.lane_decline, Some(LaneDecline::Shrinks));
    assert_eq!(lanes(&page.doc), AROUND - 1 + 2 * 32);
}
