//! Lists whose rows must be built in full: each rule's page shows what
//! the full build shows, and defers nothing or builds the row at issue.

use super::*;

/// Rows whose text is in flow: the list's width comes from its rows.
fn flow_row(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let row = element(doc, list, "row", Some(&format!("rowtextinflow{index}")));
    element(doc, row, "cell b", Some("Alice Baker"));
    row
}

#[test]
fn rows_with_in_flow_content_in_a_list_sized_by_its_content_are_built_in_full() {
    // Given, When: the list is as wide as its widest row's text
    let css = format!("{CSS} .list {{ width: max-content; }}");
    let (full, skip) = (
        page_of(false, &css, flow_row),
        page_of(true, &css, flow_row),
    );

    // Then
    assert_same(VIEWPORT, &full, &skip, "the first update");
    assert_eq!(deferred(&skip), 0, "{FIX}");
}

#[test]
fn rows_under_no_horizontal_clip_are_built_in_full_and_the_scroller_scrolls_as_far_right() {
    // Given: nothing clips x, so the wide cells add to the scroller's width
    let css = format!("{CSS} .list {{ overflow: visible; }} .scroller {{ overflow-x: auto; }}");
    let (mut full, mut skip) = (page_of(false, &css, row), page_of(true, &css, row));

    // When
    both(&mut full, &mut skip, "a scroll to the far right", |page| {
        page.doc
            .borrow_mut()
            .scroll_to(page.scroller, [99999.0, 0.0]);
    });

    // Then
    let offset = seen(&full).offset.expect("the scroller scrolls");
    assert!(
        offset[0] > 100.0,
        "the wide cells scroll: {offset:?}; {FIX}"
    );
    assert_eq!(deferred(&skip), 0, "{FIX}");
}

/// The page whose list clips x and scrolls y itself, so a box below the
/// last row adds to its extent.
fn list_scrolls(defer: bool) -> Page {
    let css = format!(
        "{CSS} .scroller {{ height: auto; overflow: visible; }} \
         .list {{ height: 220px; overflow-x: hidden; overflow-y: auto; }}"
    );
    let mut page = page_of(defer, &css, row);
    page.scroller = page.list;
    page
}

#[test]
fn a_row_whose_cell_reaches_below_it_is_built_and_its_list_scrolls_as_far() {
    // Given
    let (mut full, mut skip) = (list_scrolls(false), list_scrolls(true));
    let deferred_first = deferred(&skip);
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });
    let before = seen(&full).offset.expect("the list scrolls");

    // When
    both(&mut full, &mut skip, "a scroll back to the top", |page| {
        scroll(page, 0.0);
    });
    both(
        &mut full,
        &mut skip,
        "the last row's cell made taller than its row",
        |page| {
            let last = *page.rows.last().expect("rows");
            let cell = page.doc.borrow().children(last)[1];
            page.doc
                .borrow_mut()
                .set_attribute(cell, "class", "cell b tall");
        },
    );
    both(
        &mut full,
        &mut skip,
        "a scroll to the end past the tall cell",
        |page| scroll(page, 99999.0),
    );

    // Then: rows were deferred, and the tall cell made the extent 40 px longer
    let after = seen(&full).offset.expect("the list scrolls");
    assert!(deferred_first > 40, "{deferred_first} rows deferred; {FIX}");
    assert_eq!(after[1] - before[1], 40.0, "{FIX}");
}

/// A list too short for the proof to cost less than the boxes.
#[test]
fn the_rows_of_a_short_list_are_built_in_full() {
    // Given, When: 8 rows, all but 6 off screen in a 220 px scroller
    let short = |defer| {
        let mut page = page(defer);
        for row in page.rows.drain(8..) {
            page.doc.borrow_mut().remove(row);
        }
        page.doc.borrow_mut().update(VIEWPORT).expect("updates");
        page
    };
    let (full, skip) = (short(false), short(true));

    // Then
    assert_same(VIEWPORT, &full, &skip, "the rows removed");
    assert_eq!(deferred(&skip), 0, "{FIX}");
}

#[test]
fn ink_that_reaches_further_past_a_row_off_screen_builds_no_row_near_the_viewport() {
    // Given: the first row under the viewport starts 8 px below it,
    // further than its own ink reaches
    let css = format!("{CSS} .big {{ font-size: 36px; line-height: 38px; }}");
    let made = |defer| page_of(defer, &css, row);
    let (mut full, mut skip) = (made(false), made(true));
    let before = deferred(&skip);

    // When: a row far below gets text whose ink reaches more than 8 px
    // past it
    both(&mut full, &mut skip, "large text far below", |page| {
        let text = text_of(page, 50, 1);
        let doc = &mut page.doc.borrow_mut();
        let cell = doc.children(page.rows[50])[1];
        doc.set_attribute(cell, "class", "cell b big");
        doc.set_text(text, "Al");
    });
    let bound = skip.doc.borrow().row_bound(skip.rows[50]).expect("held");
    assert!(bound.ink[1] - bound.height > 8.0, "{bound:?}; {FIX}");

    // Then: that row is still deferred, and so is the row under the
    // viewport, which is shown by its own reach and not by the furthest
    assert_eq!(deferred(&skip), before, "{FIX}");
}

/// A change off screen, and the update after it: the rows on screen are
/// sought again, and a built row found off screen is deferred again.
fn settle_twice(full: &mut Page, skip: &mut Page) {
    for name in ["Cy Dunn", "Di Eads"] {
        both(full, skip, "a rename off screen", |page| {
            let text = text_of(page, 50, 1);
            page.doc.borrow_mut().set_text(text, name);
        });
    }
}

#[test]
fn a_row_given_no_box_is_no_row_and_one_again_with_its_box() {
    // Given
    let css = format!("{CSS} .none {{ display: none; }}");
    let made = |defer| page_of(defer, &css, row);
    let (mut full, mut skip) = (made(false), made(true));
    let before = deferred(&skip);

    // When, Then: a row off screen is given `display: none`, and shown
    // again
    both(
        &mut full,
        &mut skip,
        "a row off screen with no box",
        |page| {
            let doc = &mut page.doc.borrow_mut();
            doc.set_attribute(page.rows[30], "class", "row none");
        },
    );
    assert_eq!(deferred(&skip), before - 1, "{FIX}");
    both(&mut full, &mut skip, "the row with its box again", |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.rows[30], "class", "row");
    });
    assert_eq!(deferred(&skip), before, "{FIX}");

    // When, Then: a row on screen is given no box; the rows around it
    // are still found on screen at the updates after
    both(
        &mut full,
        &mut skip,
        "a row on screen with no box",
        |page| {
            let doc = &mut page.doc.borrow_mut();
            doc.set_attribute(page.rows[2], "class", "row none");
        },
    );
    settle_twice(&mut full, &mut skip);
}

#[test]
fn a_list_given_no_box_and_its_box_again_is_as_the_full_build_has_it() {
    // Given
    let css = format!("{CSS} .none {{ display: none; }}");
    let made = |defer| page_of(defer, &css, row);
    let (mut full, mut skip) = (made(false), made(true));

    // When, Then
    both(&mut full, &mut skip, "the scroller with no box", |page| {
        let doc = &mut page.doc.borrow_mut();
        doc.set_attribute(page.scroller, "class", "scroller none");
    });
    both(
        &mut full,
        &mut skip,
        "the scroller with its box again",
        |page| {
            let doc = &mut page.doc.borrow_mut();
            doc.set_attribute(page.scroller, "class", "scroller");
        },
    );
    assert!(deferred(&skip) >= ROWS - 12, "{FIX}");
}

#[test]
fn a_built_row_taken_out_of_the_flow_leaves_the_rows_around_it_found_on_screen() {
    // Given: a row placed far below or far above, out of the rows'
    // order, which the search for the rows on screen relies on
    let css = format!(
        "{CSS} .below {{ position: absolute; top: 5000px; left: 0; width: 200px; }}
         .above {{ position: absolute; top: -5000px; left: 0; width: 200px; }}"
    );
    let made = |defer| page_of(defer, &css, row);
    for class in ["row below", "row above"] {
        // each row on screen in turn: whichever the search reads
        for out in 0..6 {
            let (mut full, mut skip) = (made(false), made(true));

            // When, Then: the rows around it are still found on screen
            // at the updates after
            both(&mut full, &mut skip, "a row out of the flow", |page| {
                let doc = &mut page.doc.borrow_mut();
                doc.set_attribute(page.rows[out], "class", class);
            });
            settle_twice(&mut full, &mut skip);
            both(&mut full, &mut skip, "a scroll", |page| scroll(page, 100.0));
        }
    }
}
