//! The edges of the lane band (entry 321, slice 5): a list in a scroll
//! container, whose scroll range and thumb follow its rows; a band that
//! starts above the view; a focused row that moves; and the changes to a
//! list's base that cross ink, which still decline (a full redraw).

use crate::support;

use support::band_page::{CLIPPED, INKED, SCROLLED, band_page, covered, view};
use support::oracle::assert_matches_full;
use vapors_dom::Dom;
use vapors_elements::{DamageDecline, Document};

#[test]
fn a_list_in_a_scroll_container_gives_known_damage_as_its_range_changes() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED} {SCROLLED}"), true);

    // When: a row removed, so the scroll range and thumb shrink
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[3]));

    // Then: the thumb is among the rects the debug check holds to the scenes
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(damage.is_some_and(|rects| !rects.is_empty()));
    assert_matches_full(&page.doc, view(), "after the removal");
}

#[test]
fn a_band_that_starts_above_the_view_is_cut_to_the_scroll_container() {
    // Given: scrolled 500px down, past row 10
    let page = band_page(100, &format!("{CLIPPED} {INKED} {SCROLLED}"), true);
    let scroller = page.scroller.expect("a scroll container");
    assert!(page.doc.borrow_mut().scroll_node_by(scroller, [0.0, 500.0]));
    page.doc.borrow_mut().update(view()).expect("updates");
    let clip = page.device_box(scroller);

    // When: row 10, above the view, removed
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[10]));

    // Then: every rect lies in the scroll container's box, grown by the
    // pixel an item's ink is cut to beyond its clip (`damage.rs` `item_ink`)
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    let rects = damage.expect("known damage");
    let clip = clip.grown(1.);
    let inside = |r: &vapors_scene::Rect| {
        r.left >= clip.left && r.top >= clip.top && r.right <= clip.right && r.bottom <= clip.bottom
    };
    assert!(
        rects.iter().all(inside),
        "a rect outside {clip:?}: {rects:?}"
    );
    assert_matches_full(&page.doc, view(), "after the removal");
}

#[test]
fn a_focused_row_that_moves_keeps_its_focus_with_known_damage() {
    // Given: row 10 holds a focused button
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);
    let button = {
        let mut doc = page.doc.borrow_mut();
        let button = doc.create_element("button");
        doc.append(page.rows[10], button);
        doc.update(view()).expect("updates");
        button
    };
    Document::focus(&page.doc, Some(button));
    page.doc.borrow_mut().update(view()).expect("updates");

    // When: a row above it removed
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[3]));

    // Then
    assert_eq!(page.doc.borrow().active_element(), Some(button));
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(damage.is_some_and(|rects| !rects.is_empty()));
    assert_matches_full(&page.doc, view(), "after the removal");
}

#[test]
fn a_list_moved_down_by_its_header_still_declines() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When: the header grows with a row removed, so the list's top moves
    let (counts, damage) = page.edited(|page| {
        let mut doc = page.doc.borrow_mut();
        doc.set_attribute(page.head, "style", "height: 60px");
        doc.remove(page.rows[3]);
    });

    // Then: a full redraw
    assert_eq!(damage, None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::FramesMoved));
}

#[test]
fn a_list_whose_clip_narrows_still_declines() {
    // Given
    let page = band_page(100, &format!("{CLIPPED} {INKED}"), false);

    // When: the list narrows with a row removed, so its clip's width changes
    let (counts, damage) = page.edited(|page| {
        let mut doc = page.doc.borrow_mut();
        doc.set_attribute(page.list, "style", "width: 300px");
        doc.remove(page.rows[3]);
    });

    // Then
    assert_eq!(damage, None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::FramesMoved));
}

#[test]
fn a_list_that_does_not_clip_its_rows_still_declines() {
    // Given: the list's rows' ink is not cut by it
    let page = band_page(100, INKED, false);

    // When
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[3]));

    // Then: a full redraw (its base holds no clip, so only its rows start elsewhere)
    assert_eq!(damage, None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::LanesMoved));
}

#[test]
fn a_removed_row_whose_absolute_child_inks_outside_the_list_declines_or_damages_that_ink() {
    // Given: row 3 holds an absolute box placed against the viewport, over
    // the header above the list, outside the list's clip
    let css = format!(
        "{CLIPPED} {INKED} .abs {{ position: absolute; left: 0; top: 0; \
        width: 50px; height: 10px; background-color: #f00; }}"
    );
    let page = band_page(100, &css, false);
    let abs = {
        let mut doc = page.doc.borrow_mut();
        let abs = doc.create_element("div");
        doc.set_attribute(abs, "class", "abs");
        doc.append(page.rows[3], abs);
        doc.update(view()).expect("updates");
        abs
    };
    let ink = page.device_box(abs);
    assert!(
        ink.bottom <= page.device_box(page.list).top,
        "the box is above the list"
    );

    // When
    let (counts, damage) = page.edited(|page| page.doc.borrow_mut().remove(page.rows[3]));

    // Then: a full redraw, or damage that covers the box's old ink
    if let Some(rects) = damage {
        assert!(
            covered(&rects, ink),
            "{ink:?} not in {rects:?}: {counts:#?}"
        );
    }
    assert_matches_full(&page.doc, view(), "after the removal");
}
