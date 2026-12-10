//! Known damage when rows of a framed lane are removed, put in or
//! reordered (entry 321, slice 5): the update names rects rather than
//! declining (`FramesMoved` when the list's clip follows its rows,
//! `LanesMoved` when later rows start elsewhere), and the rects cover
//! every change: a debug build checks them against the scenes before
//! and after (`damage_check.rs`), and each case matches a full update.

use crate::support;

use support::band_page::{CLIPPED, INKED, SHORT_ROWS, band_page, covered, view};
use support::oracle::assert_matches_full;
use vapors_dom::Dom;

/// How far a row's text ink reaches past it (`damage_since.rs`).
const INK_MARGIN: f32 = 12.;

#[test]
fn removing_rows_of_a_clipped_list_gives_known_damage() {
    // Given: the list's own background, border, rounded corners and shadow
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When: two rows apart removed, one in view
    let (counts, damage) = page.edited(|page| {
        let mut doc = page.doc.borrow_mut();
        doc.remove(page.rows[3]);
        doc.remove(page.rows[7]);
    });

    // Then
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(damage.is_some_and(|rects| !rects.is_empty()));
    assert_matches_full(&page.doc, view(), "after the removal");
}

#[test]
fn putting_rows_into_a_clipped_list_gives_known_damage() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When
    let (counts, damage) = page.edited(|page| {
        page.insert_at(3);
        page.insert_at(7);
    });

    // Then
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(damage.is_some_and(|rects| !rects.is_empty()));
    assert_matches_full(&page.doc, view(), "after the insert");
}

#[test]
fn the_damage_reaches_no_higher_than_the_last_row_that_kept_its_place() {
    // Given: a list with no ink of its own, so only its rows paint
    let page = band_page(100, CLIPPED, false);
    let kept = page.device_box(page.rows[4]);

    // When: the row after it removed
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[5]));

    // Then: nothing above row 4's bottom, but its text's ink, is damaged
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    let rects = damage.expect("known damage");
    let top = kept.bottom - INK_MARGIN;
    assert!(
        rects.iter().all(|r| r.top >= top),
        "a rect above {top}: {rects:?}"
    );
}

#[test]
fn a_sibling_after_the_list_moved_by_its_height_is_inside_the_damage() {
    // Given: short rows, so the list ends in the view and its sibling shows
    let page = band_page(100, &format!("{CLIPPED} {INKED} {SHORT_ROWS}"), false);
    let before = page.device_box(page.after);

    // When
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[3]));

    // Then: the sibling's old and new places are damaged
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    let rects = damage.expect("known damage");
    let after = page.device_box(page.after);
    assert!(before.top > after.top, "the sibling moved up");
    assert!(
        covered(&rects, before) && covered(&rects, after),
        "{rects:?}"
    );
    assert_matches_full(&page.doc, view(), "after the removal");
}

#[test]
fn a_keyed_reorder_in_a_clipped_list_gives_known_damage() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When: row 8 moved before row 3
    let (counts, damage) = page.edited(|page| {
        page.doc
            .borrow_mut()
            .insert_before(page.list, page.rows[8], Some(page.rows[3]));
    });

    // Then
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(damage.is_some_and(|rects| !rects.is_empty()));
    assert_matches_full(&page.doc, view(), "after the reorder");
}
