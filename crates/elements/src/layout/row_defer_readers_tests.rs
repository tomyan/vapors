//! Readers of a node's box other than the paint of the rows on screen:
//! a read between a write and the next update, hover, a pointer
//! capture, focus.

use std::cell::Cell;

use super::*;

#[test]
fn a_read_after_a_write_and_before_the_update_answers_as_of_the_last_update() {
    // Given
    let (full, skip) = (page(false), page(true));
    let before = seen(&full);

    // When: a row off screen is renamed, restyled and given a child,
    // and none of it is laid out yet
    for page in [&full, &skip] {
        let text = text_of(page, 40, 1);
        let mut doc = page.doc.borrow_mut();
        doc.set_text(text, "Charles Dunn Edwards");
        let cell = doc.children(page.rows[41])[1];
        doc.set_attribute(cell, "class", "cell b tall");
        let removed = doc.children(page.rows[42])[2];
        doc.remove(removed);
    }

    // Then: every node still in the tree answers as it did
    assert!(
        deferred(&skip) > 40,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
    assert_same(VIEWPORT, &full, &skip, "writes not yet laid out");
    assert_eq!(before.rows[40], seen(&skip).rows[40], "{FIX}");
    assert_eq!(before.rows[41], seen(&skip).rows[41], "{FIX}");
}

#[test]
fn the_row_hovered_keeps_its_boxes_when_a_scroll_takes_it_off_screen_under_a_held_button() {
    // Given: the mouse pressed on a cell of the third row, which captures it
    let (mut full, mut skip) = (page(false), page(true));
    let offsets = [Rc::new(Cell::new(None)), Rc::new(Cell::new(None))];
    for (page, seen) in [&full, &skip].into_iter().zip(&offsets) {
        let cell = page.doc.borrow().children(page.rows[2])[1];
        let seen = seen.clone();
        let record = move |event: &mut vapors_dom::Event| seen.set(Some(event.offset()));
        page.doc
            .borrow_mut()
            .listen(cell, "pointermove", Box::new(record));
        page.doc.borrow_mut().update(VIEWPORT).expect("updates");
        Document::pointer_moved(&page.doc, [130.0, 100.0]);
        Document::pointer_pressed(&page.doc, [130.0, 100.0]);
    }

    // When: the list scrolls the row away and the pointer moves
    both(
        &mut full,
        &mut skip,
        "a scroll under a held button",
        |page| scroll(page, 1200.0),
    );
    for page in [&full, &skip] {
        Document::pointer_moved(&page.doc, [140.0, 90.0]);
    }

    // Then: the capturing cell hears the move at the same offset
    assert!(
        offsets[0].get().is_some(),
        "the capturing cell heard the move; {FIX}"
    );
    assert_eq!(offsets[0].get(), offsets[1].get(), "{FIX}");
    assert_same(VIEWPORT, &full, &skip, "a move under a held button");
    assert!(
        deferred(&skip) > 40,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn hover_follows_the_rows_under_a_still_pointer_as_the_list_scrolls() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    for page in [&full, &skip] {
        Document::pointer_moved(&page.doc, [130.0, 100.0]);
    }
    both(&mut full, &mut skip, "a pointer move", |_| {});
    let first = seen(&full).hovered;

    // When, Then
    for y in [220.0, 1500.0, 60.0] {
        both(
            &mut full,
            &mut skip,
            "a scroll under a still pointer",
            |page| scroll(page, y),
        );
        both(&mut full, &mut skip, "the update after it", |_| {});
    }
    assert!(
        first.is_some() && seen(&full).hovered != first,
        "the hover moved; {FIX}"
    );
}

#[test]
fn a_row_given_focus_off_screen_is_built_and_refuses_deferral_while_it_can_take_focus() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When
    both(
        &mut full,
        &mut skip,
        "a cell off screen made focusable",
        |page| {
            let cell = page.doc.borrow().children(page.rows[55])[0];
            page.doc.borrow_mut().set_attribute(cell, "tabindex", "0");
        },
    );
    both(
        &mut full,
        &mut skip,
        "focus in the row off screen",
        |page| {
            let cell = page.doc.borrow().children(page.rows[55])[0];
            Document::focus(&page.doc, Some(cell));
        },
    );

    // Then
    assert!(
        seen(&skip)
            .focused
            .is_some_and(|(_, asked)| asked.0.is_some()),
        "{FIX}"
    );
    both(
        &mut full,
        &mut skip,
        "a scroll to the focused row",
        |page| scroll(page, 99999.0),
    );
    both(&mut full, &mut skip, "a scroll away from it", |page| {
        scroll(page, 0.0);
    });
}
