//! Rows built wherever a point can hit them, lists whose children may
//! not be in order, and the counts of an update of more than one pass.

use super::*;

const TALL_CSS: &str = "
    .scroller { height: 600px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
";

const UNCLIPPED_CSS: &str = "
    .list { overflow-x: clip; }
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
";

const GAP_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
    .gap { margin-top: -600px; height: 10px; }
";

/// Points over the page to 600 px down, past the 240 px viewport.
fn tall() -> Viewport {
    Viewport {
        height: 600.0,
        ..VIEWPORT
    }
}

#[test]
fn a_point_below_the_viewport_inside_the_scroller_hits_what_the_full_build_hits() {
    // Given, When: a scroller taller than the viewport
    let page = |defer| page_of(defer, TALL_CSS, row);
    let (full, skip) = (page(false), page(true));

    // Then: the rows past the scroller are deferred, and every point
    // over the scroller hits the same node
    assert!(
        deferred(&skip) >= ROWS - 17,
        "rows past the scroller; {FIX}"
    );
    assert_same(tall(), &full, &skip, "points below the viewport");
}

#[test]
fn a_list_under_no_y_clip_defers_nothing() {
    // Given, When: nothing above the rows clips y, so each can be hit
    let page = |defer| page_of(defer, UNCLIPPED_CSS, row);
    let (full, skip) = (page(false), page(true));

    // Then
    assert_eq!(deferred(&skip), 0, "every row is built; {FIX}");
    let repeated = skip.doc.borrow().updates_repeated();
    assert_eq!(repeated, 0, "and built in the first pass; {FIX}");
    assert_same(tall(), &full, &skip, "points below the viewport");
}

/// The page's row, after a box with a negative top margin at row 50.
fn row_after_gap(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    if index == 50 {
        element(doc, list, "gap", None);
    }
    row(doc, list, index)
}

/// The same, the box inside a plain block that passes its margin on.
fn row_after_wrapped_gap(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    if index == 50 {
        let wrap = element(doc, list, "wrap", None);
        element(doc, wrap, "gap", None);
    }
    row(doc, list, index)
}

#[test]
fn a_list_whose_rows_a_negative_margin_puts_out_of_order_is_built_in_full() {
    let rows: [fn(&mut Document, NodeId, usize) -> NodeId; 2] =
        [row_after_gap, row_after_wrapped_gap];
    for row in rows {
        // Given: rows 50 on start 600 px above where row 49 ends
        let page = |defer| page_of(defer, GAP_CSS, row);
        let (mut full, mut skip) = (page(false), page(true));

        // When, Then: at each scroll the page is as the full build has it
        for y in [0.0, 900.0, 1300.0, 1900.0] {
            both(&mut full, &mut skip, "a scroll", |page| scroll(page, y));
        }
        assert_eq!(deferred(&skip), 0, "no row is deferred; {FIX}");
    }
}

#[test]
fn an_update_of_two_passes_counts_the_work_of_both() {
    // Given, When: a first update, which builds every row alone and
    // then the rows on screen in full
    let skip = page(true);
    let doc = skip.doc.borrow();

    // Then: the boxes built are both passes', more than the page's rows
    // and the three boxes above them; the second pass alone builds fewer
    assert_eq!(
        doc.updates_repeated(),
        1,
        "the first update takes two passes"
    );
    let built = doc.update_counts().boxes_built;
    assert!(built >= ROWS + 3, "{built} boxes built; {FIX}");
}
