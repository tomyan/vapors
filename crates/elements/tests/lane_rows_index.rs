//! The extents index when many rows of a framed lane are put in or taken
//! out at once (entry 321, slice 6a): each row is a frame of its own, so a
//! patch of more steps than `REBUILD` makes those rows' frames again rather
//! than the whole index. The debug check compares the index with one made
//! afresh after every paint (`kept_paint_check.rs`); the oracle checks the
//! page against a full update.

use crate::support;

use support::band_page::{CLIPPED, SHORT_ROWS, band_page, view};
use support::oracle::assert_matches_full;
use vapors_dom::Dom;

/// Rows in the list, and rows put in or taken out: about 15% of the slots,
/// under the quarter at which a splice makes every index afresh (`many`),
/// and more steps than the extents index patches one by one (64).
const ROWS: usize = 400;
const CHANGED: usize = 60;

#[test]
fn rows_put_into_a_framed_list_remake_only_their_frames() {
    // Given
    let page = band_page(ROWS, &format!("{CLIPPED} {SHORT_ROWS}"), false);

    // When: a row put in before every fifth row
    let (counts, _) = page.edited(|page| {
        for at in (0..CHANGED).map(|n| n * 5) {
            page.insert_at(at);
        }
    });

    // Then: spliced and patched, the new rows' frames made, not the whole index
    assert_eq!(
        (counts.order_walks, counts.order_splices),
        (0, 1),
        "{counts:#?}"
    );
    assert_eq!(counts.index_afresh_many, 0, "{counts:#?}");
    assert_eq!(counts.index_rebuilds, 0, "{counts:#?}");
    assert!(counts.index_frames_rebuilt >= CHANGED, "{counts:#?}");
    assert_matches_full(&page.doc, view(), "after the inserts");
}

#[test]
fn rows_taken_out_of_a_framed_list_leave_the_index_as_made_afresh() {
    // Given
    let page = band_page(ROWS, &format!("{CLIPPED} {SHORT_ROWS}"), false);

    // When: every fifth row removed
    let (counts, _) = page.edited(|page| {
        let mut doc = page.doc.borrow_mut();
        for at in (0..CHANGED).map(|n| n * 5) {
            doc.remove(page.rows[at]);
        }
    });

    // Then: spliced, never made afresh; the debug check held the index to a fresh one
    assert_eq!(
        (counts.order_walks, counts.order_splices),
        (0, 1),
        "{counts:#?}"
    );
    assert_eq!(
        (counts.index_afresh_many, counts.index_rebuilds),
        (0, 0),
        "{counts:#?}"
    );
    assert_matches_full(&page.doc, view(), "after the removals");
}

#[test]
fn rows_put_in_past_a_quarter_of_the_slots_make_every_index_afresh() {
    // Given
    let page = band_page(ROWS, &format!("{CLIPPED} {SHORT_ROWS}"), false);

    // When: a row put in before each of the first 160, so the new rows' slots
    // (3 each) are over a quarter of the page's after
    let (counts, _) = page.edited(|page| {
        for at in 0..160 {
            page.insert_at(at);
        }
    });

    // Then: still a splice, but past `many`'s quarter, so counted as made afresh
    assert_eq!(
        (counts.order_walks, counts.order_splices),
        (0, 1),
        "{counts:#?}"
    );
    assert_eq!(counts.index_afresh_many, 1, "{counts:#?}");
    assert_matches_full(&page.doc, view(), "after the inserts");
}
