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
    body { overflow: hidden; }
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
    // Given, When: only the body clips, and its clip may be the
    // viewport's: nothing is known to clip the rows' y
    let page = |defer| page_of(defer, UNCLIPPED_CSS, row);
    let (full, skip) = (page(false), page(true));

    // Then
    assert_eq!(deferred(&skip), 0, "every row is built; {FIX}");
    let repeated = skip.doc.borrow().updates_repeated();
    assert_eq!(repeated, 0, "and built in the first pass; {FIX}");
    assert_same(tall(), &full, &skip, "points below the viewport");
}

/// What adds a page's row.
type RowOf = fn(&mut Document, NodeId, usize) -> NodeId;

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
    let calc = GAP_CSS.replace("margin-top: -600px", "margin-top: calc(0% - 600px)");
    let pages: [(&str, RowOf); 3] = [
        (GAP_CSS, row_after_gap),
        (GAP_CSS, row_after_wrapped_gap),
        (&calc, row_after_gap),
    ];
    for (css, row) in pages {
        // Given: rows 50 on start 600 px above where row 49 ends
        let page = |defer| page_of(defer, css, row);
        let (mut full, mut skip) = (page(false), page(true));

        // When, Then: at each scroll the page is as the full build has it
        for y in [0.0, 900.0, 1300.0, 1900.0] {
            both(&mut full, &mut skip, "a scroll", |page| scroll(page, y));
        }
        assert_eq!(deferred(&skip), 0, "no row is deferred; {FIX}");
    }
}

#[test]
fn a_list_with_a_margin_that_is_a_share_is_built_in_full() {
    // Given, When: a top margin of 5%, which the guard does not
    // resolve, and the same page with one of 5 px
    let page = |margin: &str| {
        let css = GAP_CSS.replace("margin-top: -600px", margin);
        page_of(true, &css, row_after_gap)
    };
    let (share, pixels) = (page("margin-top: 5%"), page("margin-top: 5px"));

    // Then: the share counts as if negative; the pixels defer rows
    assert_eq!(deferred(&share), 0, "no row is deferred; {FIX}");
    assert!(deferred(&pixels) > 40, "rows are deferred; {FIX}");
}

#[test]
fn an_update_of_two_passes_counts_the_work_of_both() {
    // Given, When: a first update, which builds every row alone and
    // then the rows on screen in full
    let skip = page(true);
    let doc = skip.doc.borrow();

    // Then: the boxes built are both passes'; either pass alone builds
    // fewer. The first builds every row and the three boxes above, the
    // second each row on screen and at least one box under it
    assert_eq!(
        doc.updates_repeated(),
        1,
        "the first update takes two passes"
    );
    let built = doc.update_counts().boxes_built;
    let in_full = ROWS - doc.deferred_rows();
    let both = ROWS + 3 + 2 * in_full;
    assert!(
        in_full > 0 && built >= both,
        "{built} boxes built, {both} at least; {FIX}"
    );
}

const ESCAPES_CSS: &str = "
    .scroller { height: 100px; overflow: hidden; }
    .list { position: absolute; top: 0; left: 0; width: 380px; overflow: hidden; }
    .row { position: relative; height: 40px; }
    .cell { position: absolute; top: 0; height: 39px; font-size: 12px; }
    .a { left: 4px; } .b { left: 120px; } .wide { left: 380px; width: 300px; }
";

#[test]
fn a_clip_above_an_out_of_flow_list_bounds_no_window() {
    // Given, When: a list placed by its containing block, which is
    // above the 100 px box that holds it and clips its own content
    let page = |defer| page_of(defer, ESCAPES_CSS, row);
    let (full, skip) = (page(false), page(true));

    // Then: the list, as tall as its rows, has no clip that bounds them
    // and is no list
    assert_eq!(deferred(&skip), 0, "every row is built; {FIX}");
    let repeated = skip.doc.borrow().updates_repeated();
    assert_eq!(repeated, 0, "and built once, in the first pass; {FIX}");
    assert_same(tall(), &full, &skip, "points below the viewport");
}

#[test]
fn a_list_as_tall_as_its_rows_under_a_block_has_no_clip_of_its_own() {
    // Given, When: the list's own box the only one that clips, in a
    // block's flow with no height
    let css = TALL_CSS.replace(".scroller { height: 600px; overflow-y: auto; }", "");
    let skip = page_of(true, &css, row);

    // Then: it is no list, and its rows are built once
    assert_eq!(deferred(&skip), 0, "every row is built; {FIX}");
    let repeated = skip.doc.borrow().updates_repeated();
    assert_eq!(repeated, 0, "and built in the first pass; {FIX}");
}
