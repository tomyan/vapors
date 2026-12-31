//! How many passes an update of a deferring page takes, and a list
//! that goes away between updates.

use super::*;

#[test]
fn a_scroll_a_rename_and_a_list_edit_each_take_one_pass() {
    // Given: the first update took two, finding the rows on screen
    let (mut full, mut skip) = (page(false), page(true));
    let repeated = |page: &Page| page.doc.borrow().updates_repeated();
    assert_eq!(repeated(&skip), 1, "{FIX}");

    // When
    both(&mut full, &mut skip, "a scroll of one page", |page| {
        scroll(page, 220.0);
    });
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });
    both(&mut full, &mut skip, "a rename on screen", |page| {
        let text = text_of(page, 58, 0);
        page.doc.borrow_mut().set_text(text, "#renamed");
    });
    both(&mut full, &mut skip, "a scroll to the top", |page| {
        scroll(page, 0.0);
    });
    both(
        &mut full,
        &mut skip,
        "the first forty rows removed",
        |page| {
            for row in page.rows.drain(..40) {
                page.doc.borrow_mut().remove(row);
            }
        },
    );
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
    both(&mut full, &mut skip, "a scroll of one page again", |page| {
        scroll(page, 220.0);
    });

    // Then: the rows on screen were expected each time
    assert_eq!(repeated(&skip), 1, "{FIX}");
    assert!(
        deferred(&skip) >= ROWS - 22,
        "{} rows deferred; {FIX}",
        deferred(&skip)
    );
}

#[test]
fn a_list_removed_with_its_deferred_rows_leaves_a_page_that_updates() {
    // Given
    let mut skip = page(true);
    assert!(deferred(&skip) > 0, "{FIX}");

    // When: the scroller, the list and every row are freed, then the
    // page scrolls nothing and updates
    let scroller = skip.scroller;
    skip.doc.borrow_mut().remove(scroller);
    skip.rows.clear();
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(deferred(&skip), 0, "{FIX}");
}

#[test]
fn a_scroll_a_rename_and_an_update_with_no_change_read_no_lists_rows_again() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    let read = skip.doc.borrow().row_orders_read();
    assert_eq!(read, 1, "{FIX}");

    // When
    both(&mut full, &mut skip, "a scroll", |page| scroll(page, 700.0));
    both(&mut full, &mut skip, "a rename off screen", |page| {
        let text = text_of(page, 50, 1);
        page.doc.borrow_mut().set_text(text, "Bea Cole");
    });
    let sought = skip.doc.borrow().rows_sought();
    both(&mut full, &mut skip, "no change", |_| {});

    // Then: no list is read again, and with no change no row is sought
    assert_eq!(skip.doc.borrow().row_orders_read(), read, "{FIX}");
    assert_eq!(skip.doc.borrow().rows_sought(), sought, "{FIX}");

    // When: a row is removed
    both(&mut full, &mut skip, "a row removed", |page| {
        let row = page.rows.remove(40);
        page.doc.borrow_mut().remove(row);
    });

    // Then: its list is read once more
    assert_eq!(skip.doc.borrow().row_orders_read(), read + 1, "{FIX}");
}
