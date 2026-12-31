//! A list under another list's row: only the outer list's rows are
//! deferred, and the page is as the full build has it.

use super::*;

const NESTED_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .row { position: relative; height: 400px; }
    .inner { position: absolute; top: 0; left: 0; width: 300px; }
    .mid { position: relative; height: 20px; }
    .last { height: 1px; }
    .cell { position: absolute; top: 0; left: 4px; height: 18px; font-size: 12px; }
";
const OUTER: usize = 20;

/// A row holding a list of 16 rows, each holding a cell and a list of 16
/// empty rows.
fn nested_row(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let row = element(doc, list, "row", None);
    let inner = element(doc, row, "inner", None);
    for at in 0..16 {
        let mid = element(doc, inner, "mid", None);
        element(doc, mid, "cell", Some(&format!("#{index}.{at}")));
        let innermost = element(doc, mid, "inner", None);
        for _ in 0..16 {
            element(doc, innermost, "last", None);
        }
    }
    row
}

fn pages() -> (Page, Page) {
    let page = |defer| page_at(VIEWPORT, OUTER, defer, NESTED_CSS, nested_row);
    (page(false), page(true))
}

#[test]
fn lists_three_deep_settle_and_only_the_outer_rows_are_deferred() {
    // Given, When: the first update of both pages
    let (full, skip) = pages();

    // Then: the rows of the outer list off screen and no other
    let off_screen = deferred(&skip);
    assert!(
        (OUTER - 2..OUTER).contains(&off_screen),
        "{off_screen} rows deferred of {OUTER} outer rows; {FIX}"
    );
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

#[test]
fn a_cell_under_an_inner_row_is_read_after_its_outer_row_leaves_the_screen() {
    // Given
    let (mut full, mut skip) = pages();

    // When: the first outer row leaves the screen, over two updates
    both(
        &mut full,
        &mut skip,
        "a scroll past the first row",
        |page| {
            scroll(page, 900.0);
        },
    );
    both(&mut full, &mut skip, "an update after it", |_| {});
    assert_eq!(
        deferred(&skip),
        OUTER - 1,
        "every outer row but the one on screen; {FIX}"
    );

    // Then: every node under it is read as the full build has it, and
    // again once it is back
    both(&mut full, &mut skip, "a scroll back", |page| {
        scroll(page, 0.0);
    });
}

const CARDS_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; }
    .mid { position: relative; height: 20px; }
    .cell { position: absolute; top: 0; left: 4px; height: 18px; font-size: 12px; }
";

/// A card with its list of 16 rows in flow: the card can be no row.
fn card(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let card = element(doc, list, "card", None);
    let inner = element(doc, card, "items", None);
    for at in 0..16 {
        let mid = element(doc, inner, "mid", None);
        element(doc, mid, "cell", Some(&format!("#{index}.{at}")));
    }
    card
}

#[test]
fn a_list_in_a_card_that_can_be_no_row_defers_its_rows() {
    // Given, When: 20 cards in a clipped container, each holding a list
    let page = |defer| page_at(VIEWPORT, OUTER, defer, CARDS_CSS, card);
    let (full, skip) = (page(false), page(true));

    // Then: the cards' rows off screen are deferred, though the cards
    // are children of a container shaped as a list
    let off_screen = deferred(&skip);
    assert!(
        off_screen >= OUTER * 16 - 16,
        "{off_screen} of {} rows deferred; {FIX}",
        OUTER * 16
    );
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

const LATER_CSS: &str = "
    .scroller { height: 220px; overflow-y: auto; }
    .list { overflow: hidden; display: flex; flex-direction: column; }
    .block { display: block; }
    .row { position: relative; height: 400px; flex-shrink: 0; }
    .inner { position: absolute; top: 0; left: 0; width: 300px; }
    .mid { position: relative; height: 20px; }
    .cell { position: absolute; top: 0; left: 4px; height: 18px; font-size: 12px; }
";

/// A row holding one list of 16 rows.
fn row_of_rows(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let row = element(doc, list, "row", None);
    let inner = element(doc, row, "inner", None);
    for at in 0..16 {
        let mid = element(doc, inner, "mid", None);
        element(doc, mid, "cell", Some(&format!("#{index}.{at}")));
    }
    row
}

#[test]
fn a_list_in_an_out_of_flow_box_with_no_clip_defers_nothing_and_its_container_can() {
    // Given: the outer container a flex column, and each inner list in
    // an absolute box that clips nothing: what clips it is its
    // containing block's chain, which is not read, so it is no list
    let page = |defer| page_at(VIEWPORT, OUTER, defer, LATER_CSS, row_of_rows);
    let (mut full, mut skip) = (page(false), page(true));
    assert_eq!(deferred(&skip), 0, "no inner row is deferred; {FIX}");

    // When: the outer container becomes a block, and so a list
    both(&mut full, &mut skip, "the container made a block", |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.list, "class", "list block");
    });

    // Then: only its rows off screen are deferred, and each node under
    // them is read as the full build has it
    assert_eq!(
        deferred(&skip),
        OUTER - 1,
        "the outer rows off screen; {FIX}"
    );
}
