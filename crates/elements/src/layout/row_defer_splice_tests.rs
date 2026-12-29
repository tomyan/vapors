//! A scroll that brings a whole new window of deferred rows in, to the
//! end of the list and back to the top, splices the paint order: the
//! scroller's thumb moves after the last row put in, or back after the
//! last row kept, instead of the order being walked whole. Each page's
//! paint is the one a fresh paint of it makes (the debug build checks
//! every paint, `kept_paint_check.rs`), and shows what the full build
//! shows.

use super::*;

const SPLICE_FIX: &str = "a scroll that swaps the deferred rows in view must splice the paint \
    order, moving the scroller's thumb (kept_order_thumbs.rs); reproduce: cargo test -p \
    vapors-elements row_defer::tests::splice";

/// The paint-order walks, splices and splice declines of the last update.
fn order_work(page: &Page) -> (usize, usize, usize) {
    let counts = page.doc.borrow().update_counts();
    (
        counts.order_walks,
        counts.order_splices,
        counts.splices_declined,
    )
}

#[test]
fn a_scroll_to_the_end_of_a_deferred_list_splices_the_paint_order() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });

    // Then
    assert_eq!(
        order_work(&skip),
        (0, 1, 0),
        "walks, splices, declines; {SPLICE_FIX}"
    );
}

#[test]
fn a_scroll_from_the_end_back_to_the_top_splices_the_paint_order() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    both(&mut full, &mut skip, "a scroll to the end", |page| {
        scroll(page, 99999.0);
    });

    // When
    both(&mut full, &mut skip, "a scroll to the top", |page| {
        scroll(page, 0.0);
    });

    // Then
    assert_eq!(
        order_work(&skip),
        (0, 1, 0),
        "walks, splices, declines; {SPLICE_FIX}"
    );
}

#[test]
fn a_spliced_scroll_to_the_end_paints_what_a_page_first_painted_there_paints() {
    // Given: one page spliced to the end, one first painted there
    let spliced = page(true);
    scroll(&spliced, 99999.0);
    spliced.doc.borrow_mut().update(VIEWPORT).expect("updates");
    let fresh = page(true);
    scroll(&fresh, 99999.0);
    fresh.doc.borrow_mut().update(VIEWPORT).expect("updates");

    // When
    let (spliced, fresh) = (spliced.doc.borrow(), fresh.doc.borrow());
    let items = |doc: &Document| {
        doc.painted()
            .expect("painted")
            .scene()
            .items()
            .collect::<Vec<_>>()
    };

    // Then
    assert_eq!(items(&spliced), items(&fresh), "{SPLICE_FIX}");
}
