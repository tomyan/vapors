//! Styles that read the viewport follow a resize, and a scale change
//! starts from nothing, as before `resize_keeps_styles.rs`
//! (docs/plans/resize-keeps-styles.md, "What must not change"). Each
//! test holds the resized document against the same document updated
//! from scratch at that viewport, so it fails for an update that keeps
//! a style the new viewport changes.

use crate::support;

use support::resize_page::{ALL, at, page, scaled};

const RED: &str = "rgb(255 0 0)";

#[test]
fn a_min_width_rule_applies_and_stops_as_the_width_crosses_it() {
    // Given
    let css = "@media (min-width: 500px) { .note { color: red; } }";
    let page = page(css, at(400.0, 300.0));
    let unset = page.color(page.note);
    assert_ne!(unset, RED);

    // When, Then: below, across, above, and back, on the kept document
    // The note's style read the width at every one, so each size change
    // restyles everything.
    for (width, red) in [(450.0, false), (600.0, true), (700.0, true), (400.0, false)] {
        let counts = page.update(at(width, 300.0));
        assert_eq!(page.color(page.note) == RED, red, "at {width}");
        assert_eq!(counts.elements_restyled, ALL, "at {width}: {counts:#?}");
    }
    page.assert_fresh_at(at(600.0, 300.0), "across again");
    assert_eq!(page.color(page.note), RED);
}

#[test]
fn a_max_height_rule_follows_a_height_change() {
    // Given
    let css = "@media (max-height: 200px) { .note { color: red; } }";
    let page = page(css, at(400.0, 300.0));

    // When
    page.update(at(400.0, 150.0));

    // Then
    assert_eq!(page.color(page.note), RED);
    page.assert_fresh_at(at(400.0, 150.0), "shorter");
}

#[test]
fn an_orientation_rule_follows_the_window_as_it_turns() {
    // Given
    let css = "@media (orientation: portrait) { .note { color: red; } }";
    let page = page(css, at(400.0, 300.0));
    assert_ne!(page.color(page.note), RED);

    // When
    page.update(at(300.0, 400.0));

    // Then
    assert_eq!(page.color(page.note), RED);
    page.assert_fresh_at(at(300.0, 400.0), "turned");
}

#[test]
fn a_size_condition_behind_a_false_resolution_condition_follows_a_later_scale() {
    // Given: at 1x the resolution test fails first, so the width may
    // never be evaluated; a scale change must still start from nothing
    let css = "@media (min-resolution: 2dppx) and (min-width: 500px) { .note { color: red; } }";
    let page = page(css, at(400.0, 300.0));

    // When
    page.update(at(600.0, 300.0));
    assert_ne!(page.color(page.note), RED);
    page.update(scaled(600.0, 300.0, 2.0));

    // Then
    assert_eq!(page.color(page.note), RED);
    page.update(scaled(400.0, 300.0, 2.0));
    assert_ne!(page.color(page.note), RED);
    page.assert_fresh_at(scaled(400.0, 300.0, 2.0), "narrower at 2x");
}

#[test]
fn a_vw_width_in_a_sheet_follows_the_width() {
    // Given
    let page = page(".cell { width: 20vw; }", at(400.0, 300.0));
    assert_eq!(page.rect(page.cells[0])[2], 80.0);

    // When
    let counts = page.update(at(600.0, 300.0));

    // Then
    assert_eq!(counts.elements_restyled, ALL, "{counts:#?}");
    assert_eq!(page.rect(page.cells[9])[2], 120.0);
    page.assert_fresh_at(at(600.0, 300.0), "wider");
}

#[test]
fn a_vw_length_through_a_custom_property_follows_the_width() {
    // Given: the unit is written on body; the cell uses it
    let css = "body { --cell: 10vw; } .cell { width: var(--cell); }";
    let page = page(css, at(400.0, 300.0));
    assert_eq!(page.rect(page.cells[0])[2], 40.0);

    // When
    page.update(at(600.0, 300.0));

    // Then
    assert_eq!(page.rect(page.cells[0])[2], 60.0);
    page.assert_fresh_at(at(600.0, 300.0), "wider");
}

#[test]
fn a_vh_font_size_follows_the_height_where_it_is_inherited() {
    // Given: only body's style reads the viewport; the cells inherit px
    let page = page("body { font-size: 5vh; }", at(400.0, 300.0));
    let before = page.rect(page.note)[3];

    // When
    page.update(at(400.0, 600.0));

    // Then
    assert!(page.rect(page.note)[3] > before);
    page.assert_fresh_at(at(400.0, 600.0), "taller");
}

#[test]
fn a_scale_change_restyles_every_element_and_builds_every_box() {
    for (step, viewport) in [
        ("scale alone", scaled(400.0, 300.0, 2.0)),
        ("scale with a size change", scaled(200.0, 150.0, 2.0)),
    ] {
        // Given
        let page = page("", at(400.0, 300.0));
        let built = page.doc.borrow().update_counts().boxes_built;

        // When
        let counts = page.update(viewport);

        // Then
        assert_eq!(counts.elements_restyled, ALL, "{step}: {counts:#?}");
        assert_eq!(counts.boxes_built, built, "{step}: {counts:#?}");
        page.assert_fresh_at(viewport, step);
    }
}

#[test]
fn a_scale_change_after_kept_size_changes_starts_from_nothing() {
    // Given: two size changes that kept the styles
    let page = page("", at(400.0, 300.0));
    page.update(at(300.0, 300.0));
    page.update(at(500.0, 200.0));

    // When
    let counts = page.update(scaled(500.0, 200.0, 2.0));

    // Then
    assert_eq!(counts.elements_restyled, ALL, "{counts:#?}");
    page.assert_fresh_at(scaled(500.0, 200.0, 2.0), "2x");
}

#[test]
fn a_resolution_rule_applies_when_the_scale_reaches_it() {
    // Given
    let css = "@media (min-resolution: 2dppx) { .note { color: red; } }";
    let page = page(css, at(400.0, 300.0));
    assert_ne!(page.color(page.note), RED);

    // When
    page.update(scaled(400.0, 300.0, 2.0));

    // Then
    assert_eq!(page.color(page.note), RED);
    page.assert_fresh_at(scaled(400.0, 300.0, 2.0), "2x");
}
