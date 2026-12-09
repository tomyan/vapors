//! Paint revisions and unknown damage (`Painted::damage_since` gives
//! `None`): a revision not the one replaced, a splice declined walk, a
//! scroll, and a paint holding live content (a `gpu-surface`, whose
//! pixels change with no update) even at its own revision; each decline
//! named in `UpdateCounts::damage_decline`.

use crate::damage_since::{SLOTS, damage_since, page, revision};
use crate::support;

use support::layers_page::layers_page;
use support::splice_page::updated;
use support::{document, element, viewport};
use vapors_dom::Dom;
use vapors_elements::DamageDecline;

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

#[test]
fn a_paint_with_a_surface_reports_unknown_damage_at_its_own_revision() {
    // Given: a page with a surface, updated twice with no change between
    let mut doc = document();
    let body = doc.body();
    let surface = element(&mut doc, body, "gpu-surface", "view");
    doc.set_attribute(surface, "name", "track");
    let css = "body { margin: 0; } .view { display: block; width: 20px; height: 20px; }";
    doc.add_stylesheet("app.css", css).expect("parses");
    doc.update(viewport(200.0, 200.0)).expect("updates");
    doc.update(viewport(200.0, 200.0)).expect("updates");

    // When
    let painted = doc.painted().unwrap();
    let damage = painted.damage_since(painted.revision());

    // Then
    assert_eq!(damage, None);
}
