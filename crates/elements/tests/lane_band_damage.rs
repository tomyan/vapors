//! Known damage when rows of a framed lane are removed or put in (entry
//! 321, slice 5): the update names rects rather than declining
//! (`FramesMoved` when the list's clip follows its rows, `LanesMoved`
//! when later rows start elsewhere), and each case matches a full update.
//! These tests do not pin that the rects cover every change: the debug
//! check (`damage_check.rs`) reads the scenes through the frames as they
//! are after the update, so a removed row's parts (its frame is gone) and
//! a moved row's old place are not in its "before". The GPU tests pin
//! coverage (`app` `gpu_damage_lane_band_tests.rs`, `gui-bench-app`
//! `gpu_filter_band_pixels.rs`): each frame equals a full draw.
//! A reorder still declines (`OrderWalked`), outside the slice.

use crate::support;

use support::band_page::{CLIPPED, INKED, SHORT_ROWS, band_page, covered, view};
use support::oracle::assert_matches_full;
use vapors_dom::Dom;
use vapors_elements::DamageDecline;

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
fn the_damage_reaches_no_higher_than_the_lists_clip() {
    // Given: a list with no ink of its own, below a header
    let page = band_page(100, CLIPPED, false);
    let list = page.device_box(page.list);

    // When: a row in view removed
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[5]));

    // Then: the header above the list's clip is not damaged, but for
    // the pixel an ink read grows a clip by (`damage::inked`)
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    let rects = damage.expect("known damage");
    assert!(
        rects.iter().all(|r| r.top >= list.top - 1.),
        "a rect above {}: {rects:?}",
        list.top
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
fn a_keyed_reorder_in_a_clipped_list_still_declines_as_its_order_is_walked() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When: row 8 moved before row 3
    let (counts, damage) = page.edited(|page| {
        page.doc
            .borrow_mut()
            .insert_before(page.list, page.rows[8], Some(page.rows[3]));
    });

    // Then: a full redraw; reorders are outside slice 5 (the paint order
    // is walked again, a decline of its own), and a later slice flips this
    assert_eq!(damage, None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::OrderWalked));
    assert_matches_full(&page.doc, view(), "after the reorder");
}
