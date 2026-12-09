//! Paint damage (`Painted::damage_since`): the device-pixel rects that
//! cover every pixel an update can have changed since a revision a
//! renderer drew, or `None` (unknown: draw in full) with the reason in
//! `UpdateCounts::damage_decline`. A debug build checks each update's
//! rects against the scenes before and after it (`damage_check.rs`).

use crate::support;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{DamageDecline, Document};
use vapors_scene::Rect;

use support::layers_page::{LayersPage, layers_page};
use support::splice_page::updated;

const SLOTS: usize = 6;

fn page() -> LayersPage {
    layers_page(8, SLOTS, &[])
}

fn revision(page: &LayersPage) -> u64 {
    page.rows.doc.borrow().painted().unwrap().revision()
}

fn damage_since(page: &LayersPage, drawn: u64) -> Option<Vec<Rect>> {
    let doc = page.rows.doc.borrow();
    doc.painted()
        .unwrap()
        .damage_since(drawn)
        .map(<[Rect]>::to_vec)
}

/// `node`'s border box on the page, in device pixels.
fn device_box(doc: &Document, node: NodeId) -> Rect {
    let painted = doc.painted().unwrap();
    let (b, s) = (painted.border_box(node).unwrap(), painted.scale());
    Rect::new(b.x * s, b.y * s, (b.x + b.width) * s, (b.y + b.height) * s)
}

fn covered(rects: &[Rect], area: Rect) -> bool {
    rects.iter().any(|r| {
        r.left <= area.left && r.top <= area.top && r.right >= area.right && r.bottom >= area.bottom
    })
}

/// How far a text's ink reaches past its row: the run's ink is its
/// glyphs' line box and side bearings, grown by the fringe (8.0 above
/// and 2.8 below a 24 px row, measured).
const INK_MARGIN: f32 = 12.;

/// Every rect lies within `area`, grown by `INK_MARGIN`.
fn all_within(rects: &[Rect], area: Rect) -> bool {
    let area = area.grown(INK_MARGIN);
    rects.iter().all(|r| covered(&[area], *r))
}

#[test]
fn an_update_that_changes_nothing_reports_no_damage() {
    // Given
    let page = page();
    let drawn = revision(&page);

    // When
    updated(&page.rows);

    // Then
    assert_eq!(damage_since(&page, drawn), Some(Vec::new()));
}

#[test]
fn a_bar_put_in_reports_a_rect_over_it_and_nothing_outside_its_slot() {
    // Given
    let page = page();
    let drawn = revision(&page);

    // When
    let bar = page.put(2, "", false);
    updated(&page.rows);

    // Then
    let rects = damage_since(&page, drawn).expect("a spliced insert is certified");
    let doc = page.rows.doc.borrow();
    assert!(covered(&rects, device_box(&doc, bar)), "{rects:?}");
    assert!(
        all_within(&rects, device_box(&doc, page.slots[2])),
        "{rects:?}"
    );
}

#[test]
fn a_bar_taken_out_reports_a_rect_over_where_it_was() {
    // Given
    let page = page();
    let bar = page.put(4, "", false);
    updated(&page.rows);
    let was = device_box(&page.rows.doc.borrow(), bar);
    let drawn = revision(&page);

    // When
    page.take(&[bar]);
    updated(&page.rows);

    // Then
    let rects = damage_since(&page, drawn).expect("a spliced removal is certified");
    assert!(covered(&rects, was), "{rects:?}");
}

#[test]
fn bars_put_in_under_several_slots_report_a_rect_over_each() {
    // Given
    let page = page();
    let drawn = revision(&page);

    // When
    let bars = page.put_in_each(&[0, 3, 5], "");
    updated(&page.rows);

    // Then
    let rects = damage_since(&page, drawn).expect("certified");
    let doc = page.rows.doc.borrow();
    for bar in bars {
        assert!(covered(&rects, device_box(&doc, bar)), "{rects:?}");
    }
    assert!(all_within(&rects, device_box(&doc, page.plot)), "{rects:?}");
}

#[test]
fn a_row_restyled_in_place_reports_a_rect_over_the_row_only() {
    // Given
    let page = page();
    let row = page.rows.rows[1].element;
    let drawn = revision(&page);

    // When
    page.rows
        .doc
        .borrow_mut()
        .set_attribute(row, "style", "background-color: #fde68a;");
    updated(&page.rows);

    // Then
    let rects = damage_since(&page, drawn).expect("certified");
    let doc = page.rows.doc.borrow();
    assert!(covered(&rects, device_box(&doc, row)), "{rects:?}");
    assert!(all_within(&rects, device_box(&doc, row)), "{rects:?}");
}

#[test]
fn damage_since_a_revision_not_the_one_replaced_is_unknown() {
    // Given: a paint between the drawn one and now
    let page = page();
    let drawn = revision(&page);
    page.put(1, "", false);
    updated(&page.rows);

    // When
    page.put(2, "", false);
    updated(&page.rows);

    // Then
    assert_eq!(damage_since(&page, drawn), None);
}

#[test]
fn every_paint_that_changes_something_has_a_new_revision() {
    // Given
    let page = page();
    let first = revision(&page);

    // When
    page.put(1, "", false);
    updated(&page.rows);

    // Then
    assert_ne!(revision(&page), first);
}

#[test]
fn a_splice_declined_walk_is_unknown_and_names_its_decline() {
    // Given
    let page = page();
    let drawn = revision(&page);

    // When: a bar with z-index 0 put in, which the splice declines
    page.put(1, "flat", false);
    let counts = updated(&page.rows);

    // Then
    assert!(counts.splice_decline.is_some(), "{counts:#?}");
    assert_eq!(damage_since(&page, drawn), None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::OrderWalked));
}

#[test]
fn a_scroll_is_unknown_and_names_its_decline() {
    // Given: more rows than the viewport holds
    let page = layers_page(30, SLOTS, &[]);
    page.rows.body_scrolls();
    updated(&page.rows);
    let drawn = revision(&page);

    // When
    assert!(page.rows.scroll_body(2.), "the body scrolls");
    let counts = updated(&page.rows);

    // Then
    assert_eq!(damage_since(&page, drawn), None);
    assert_eq!(counts.damage_decline, Some(DamageDecline::FramesMoved));
}

#[test]
fn a_certified_update_names_no_decline_and_counts_its_rects() {
    // Given
    let page = page();

    // When
    page.put_in_each(&[0, 1], "");
    let counts = updated(&page.rows);

    // Then
    assert_eq!(counts.damage_decline, None, "{counts:#?}");
    assert!(counts.damage_rects >= 2, "{counts:#?}");
}
