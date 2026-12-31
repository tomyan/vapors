//! Scrolls, edits and window changes on a page with deferred rows.

use super::*;

#[test]
fn most_rows_of_a_long_list_are_deferred_and_the_page_shows_what_the_full_build_shows() {
    // Given, When
    let (full, skip) = (page(false), page(true));

    // Then
    assert_same(VIEWPORT, &full, &skip, "the first update");
    assert_eq!(deferred(&full), 0, "{FIX}");
    assert!(
        deferred(&skip) >= ROWS - 10,
        "{} rows deferred of {ROWS}; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn scrolls_and_renames_leave_the_page_as_the_full_build_has_it() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When, Then: each step leaves the two pages alike
    both(&mut full, &mut skip, "a scroll of one page", |page| {
        scroll(page, 220.0);
    });
    both(&mut full, &mut skip, "a rename off screen", |page| {
        let text = text_of(page, 40, 1);
        page.doc.borrow_mut().set_text(text, "Charles Dunn Edwards");
    });
    both(
        &mut full,
        &mut skip,
        "a scroll to the renamed row",
        |page| scroll(page, 1500.0),
    );
    both(&mut full, &mut skip, "a rename on screen", |page| {
        let text = text_of(page, 40, 0);
        page.doc.borrow_mut().set_text(text, "#renamed");
    });
    both(
        &mut full,
        &mut skip,
        "a cell made taller than its row off screen",
        |page| {
            let cell = page.doc.borrow().children(page.rows[5])[1];
            page.doc
                .borrow_mut()
                .set_attribute(cell, "class", "cell b tall");
        },
    );
    both(&mut full, &mut skip, "a cell hidden off screen", |page| {
        let cell = page.doc.borrow().children(page.rows[6])[1];
        page.doc
            .borrow_mut()
            .set_attribute(cell, "class", "cell b hidden");
    });
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });
    both(&mut full, &mut skip, "a scroll to the top", |page| {
        scroll(page, 0.0);
    });
    assert!(
        deferred(&skip) >= ROWS - 12,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn rows_removed_inserted_and_given_children_leave_the_page_as_the_full_build_has_it() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });

    // When, Then
    both(&mut full, &mut skip, "half the rows removed", |page| {
        for row in page.rows.drain(10..40) {
            page.doc.borrow_mut().remove(row);
        }
    });
    both(
        &mut full,
        &mut skip,
        "thirty rows inserted at the front",
        |page| {
            let first = page.rows[0];
            for index in 0..30 {
                let mut doc = page.doc.borrow_mut();
                let new = row(&mut doc, page.list, 100 + index);
                doc.insert_before(page.list, new, Some(first));
                page.rows.insert(index, new);
            }
        },
    );
    both(&mut full, &mut skip, "a scroll to the top", |page| {
        scroll(page, 0.0);
    });
    both(
        &mut full,
        &mut skip,
        "a child added to a row off screen",
        |page| {
            let mut doc = page.doc.borrow_mut();
            element(&mut doc, page.rows[50], "cell b", Some("added"));
        },
    );
    both(
        &mut full,
        &mut skip,
        "a text removed from a row off screen",
        |page| {
            let text = text_of(page, 51, 1);
            page.doc.borrow_mut().remove(text);
        },
    );
    assert!(
        deferred(&skip) >= ROWS - 12,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn a_window_made_narrower_and_shorter_leaves_the_page_as_the_full_build_has_it() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    let narrow = Viewport {
        width: 200.0,
        height: 120.0,
        ..VIEWPORT
    };

    // When, Then
    both_at(
        narrow,
        &mut full,
        &mut skip,
        "a narrower and shorter window",
        |_| {},
    );
    both_at(
        narrow,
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
    both_at(
        narrow,
        &mut full,
        &mut skip,
        "a scroll to the end past the tall cell",
        |page| {
            scroll(page, 99999.0);
        },
    );
    both_at(
        VIEWPORT,
        &mut full,
        &mut skip,
        "the first window again",
        |_| {},
    );
    assert!(
        deferred(&skip) >= ROWS - 12,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn a_scale_change_leaves_the_page_as_the_full_build_has_it() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When, Then
    for scale in [2.0, 1.5, 1.25, 1.0] {
        let scaled = Viewport { scale, ..VIEWPORT };
        both_at(scaled, &mut full, &mut skip, "a scale change", |_| {});
        assert!(deferred(&skip) > 30, "rows are deferred at {scale}; {FIX}");
        both_at(
            scaled,
            &mut full,
            &mut skip,
            "a scroll at the scale",
            |page| scroll(page, 700.0),
        );
        both_at(scaled, &mut full, &mut skip, "a scroll back", |page| {
            scroll(page, 0.0);
        });
    }
}

#[test]
fn a_list_of_300_rows_first_laid_out_at_a_fractional_scale_is_as_the_full_build_has_it() {
    for scale in [1.5, 1.25] {
        // Given: more rows than a lane keeps in one leaf, at a scale
        // where a row's edges are not whole device pixels apart
        let viewport = Viewport { scale, ..VIEWPORT };
        let made = |defer| page_at(viewport, 300, defer, CSS, row);
        let (mut full, mut skip) = (made(false), made(true));
        assert_same(viewport, &full, &skip, "the first update");

        // When, Then
        both_at(
            viewport,
            &mut full,
            &mut skip,
            "a scroll to the middle",
            |page| scroll(page, 5000.0),
        );
        both_at(
            viewport,
            &mut full,
            &mut skip,
            "a rename off screen",
            |page| {
                let text = text_of(page, 290, 1);
                page.doc.borrow_mut().set_text(text, "Charles Dunn Edwards");
            },
        );
        both_at(
            viewport,
            &mut full,
            &mut skip,
            "a scroll to the end",
            |page| scroll(page, 99999.0),
        );
        assert!(
            deferred(&skip) >= 280,
            "{} rows deferred at {scale}; {FIX}",
            deferred(&skip)
        );
    }
}
