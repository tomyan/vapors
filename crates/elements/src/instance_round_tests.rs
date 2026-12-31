//! The bounded round after the style pass (`restyle_refused.rs`): what it restyles reaches the kept state as the first round's
//! does, and an update failing with roots recorded leaves none behind.

use vapors_dom::Dom;

use crate::update::Viewport;

use super::select::FailAt;
use super::selected_page::{
    FIX, ROWS, empty_page, mount_root_only, mount_row, page, page_with, scene, viewport,
};

/// Rows E4 refuses, whatever the rest of the sheet.
const ROUNDED: &str = ".row { border-radius: 4px; }";

#[test]
fn a_viewport_size_read_only_in_the_round_restyles_the_page_on_a_resize() {
    // Given: a body rule that matches only once the rows' cells are
    // nodes, after the round, and reads the viewport's width; the cells
    // sized from it
    let css = format!("{ROUNDED} .cell {{ width: 50%; }}");
    let global = "body:has(.cell) { width: 50vw; }";
    let resized = Viewport {
        width: 300.0,
        ..viewport()
    };
    let scenes = [true, false].map(|selected| {
        let (mut doc, _) = page_with(&css, global, selected);
        doc.update(viewport()).expect("the page updates");

        // When: the viewport widens
        doc.update(resized).expect("the resized page updates");
        scene(&doc)
    });

    // Then: the body took the new width, as with selection off
    let [ours, theirs] = scenes;
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_has_rule_on_the_body_that_reaches_a_member_restyles_the_body_in_the_round() {
    // Given: a body rule reaching the rows' cells (E8 refuses every
    // row): it matches only once the cells are nodes, and colours the
    // body's text
    let global = "body:has(.cell) { color: rgb(7 8 9); }";
    let [ours, theirs] = [true, false].map(|selected| {
        let (mut doc, _) = page_with("", global, selected);

        // When
        doc.update(viewport()).expect("the page updates");
        (scene(&doc), doc.compact_counts().refused_style)
    });

    // Then: every row made ordinary, the text in the body's new colour
    assert_eq!(ours.1, ROWS, "every row refused\n{FIX}");
    assert_eq!(ours.0, theirs.0, "{FIX}");
}

#[test]
fn a_restyle_failing_after_a_root_is_recorded_leaves_none_recorded() {
    failed_update_leaves_none_recorded(FailAt::Restyle);
}

#[test]
fn a_round_failing_with_a_root_recorded_leaves_none_recorded() {
    failed_update_leaves_none_recorded(FailAt::Round);
}

fn failed_update_leaves_none_recorded(at: FailAt) {
    // Given: rows E4 refuses, and a failure injected at `at`
    let (mut doc, _) = page(ROUNDED, true);
    doc.instances.compact.fail = Some(at);

    // When
    let failed = doc.update(viewport());

    // Then: the update fails, nothing recorded is left, and without the
    // failure the page updates with every row made ordinary once
    assert!(failed.is_err(), "{at:?}: the injected failure\n{FIX}");
    assert!(
        doc.instances.compact.refused_roots.is_empty(),
        "{at:?}: refused roots left\n{FIX}"
    );
    doc.instances.compact.fail = None;
    doc.update(viewport()).expect("the page updates");
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.refused_style, counts.live),
        (ROWS, 0),
        "{at:?}\n{FIX}"
    );
}

#[test]
fn a_row_first_met_unstyled_and_then_refused_counts_as_refused_at_its_first_style() {
    // Given: rows E4 refuses; a body class giving the first row a style
    // its used style refuses (one axis clipped), so that update fails
    // and the verdict meets that row with no used style (Unstyled)
    let global = ".u .row:first-child { overflow-x: clip; overflow-y: visible; }";
    let (mut doc, _) = page_with(ROUNDED, global, true);
    let body = doc.body();
    doc.set_attribute(body, "class", "u");
    assert!(
        doc.update(viewport()).is_err(),
        "the one-axis clip fails the update\n{FIX}"
    );

    // When: the class goes
    doc.set_attribute(body, "class", "");
    doc.update(viewport()).expect("the fixed page updates");

    // Then: the unstyled row was never admitted, so its refusal is a
    // first one, not an invalidation
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.refused_style, counts.invalidated, counts.live),
        (ROWS, 0, 0),
        "{FIX}"
    );
}

#[test]
fn the_first_update_refuses_rounded_rows_below_the_viewport_as_on_screen_ones() {
    // Given: rounded rows (E4), the second and third wholly below the
    // viewport's 100 px, compact before the first update
    let (mut doc, _) = page(".row { height: 200px; border-radius: 12px; }", true);
    assert_eq!(doc.compact_counts().live, ROWS, "compact before\n{FIX}");

    // When
    doc.update(viewport()).expect("the page updates");

    // Then: the first style pass judged every row, off-screen or not
    let counts = doc.compact_counts();
    assert_eq!(
        (counts.refused_style, counts.live),
        (ROWS, 0),
        "every rounded row refused at the first update\n{FIX}"
    );
}

#[test]
fn a_compact_sibling_a_has_rule_reaches_once_its_neighbour_is_materialised_is_made_ordinary() {
    // Given: a row with a cell, which E8 refuses (the `:has()` finds its
    // cell), then a root-only row, which E8 admits; the rule clips the
    // root-only row (E3) only once the first row's cell is a node
    let css = ".row:has(.cell) + .row { overflow: hidden; }";
    let [ours, theirs] = [true, false].map(|selected| {
        let mut doc = empty_page(css, selected);
        mount_row(&mut doc);
        let second = mount_root_only(&mut doc);
        let body = doc.body();
        doc.append(body, second);

        // When: the first update refuses the first row and materialises
        // it, and its round restyles the second row
        doc.update(viewport()).expect("the page updates");
        (scene(&doc), doc.compact_counts())
    });

    // Then: the second row is made ordinary in the same update, its
    // refusal counted as an invalidation, and the page paints as with
    // selection off
    let counts = ours.1;
    assert_eq!(
        (counts.refused_style, counts.invalidated, counts.live),
        (1, 1, 0),
        "{FIX}"
    );
    assert_eq!(ours.0, theirs.0, "{FIX}");
}

/// `pairs` of a row with a cell then a root-only row, under a rule that
/// clips a row after one whose cell is a node; updated once, with
/// selection on or off. The scene and what selection did.
fn pairs_updated(pairs: usize, selected: bool) -> (String, super::select::CompactCounts, usize) {
    let css = ".row:has(.cell) + .row { overflow: hidden; }";
    let mut doc = empty_page(css, selected);
    let body = doc.body();
    for _ in 0..pairs {
        mount_row(&mut doc);
        let second = mount_root_only(&mut doc);
        doc.append(body, second);
    }
    doc.update(viewport()).expect("the page updates");
    let rounds = doc.instances.compact.rounds;
    (scene(&doc), doc.compact_counts(), rounds)
}

#[test]
fn rows_a_materialise_round_refuses_are_made_ordinary_in_one_more_round_however_many() {
    for pairs in [1, 3] {
        // Given: `pairs` rows E8 refuses, each followed by a row E8
        // admits and the first round's materialise makes the rule clip
        // When: the page updates
        let (ours, counts, rounds) = pairs_updated(pairs, true);
        let (theirs, ..) = pairs_updated(pairs, false);

        // Then: the cell rows go in the first round, every root-only row
        // in the second, and the page paints as with selection off
        assert_eq!(rounds, 2, "{pairs} pairs\n{FIX}");
        assert_eq!(
            (counts.refused_style, counts.invalidated, counts.live),
            (pairs, pairs, 0),
            "{pairs} pairs\n{FIX}"
        );
        assert_eq!(ours, theirs, "{pairs} pairs\n{FIX}");
    }
}
