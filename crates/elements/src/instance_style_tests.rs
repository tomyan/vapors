//! A node-free instance's members against the same template mounted
//! node by node: the styles the proof mode cannot answer and refuses,
//! and the root's restyle that must reach the members' boxes and paint.

use super::test_page::{FIX, cell_boxes, page, refusal, scene, themed, viewport};

#[test]
fn a_state_rule_matching_a_member_refuses_naming_the_rule() {
    for css in [
        ".cell:hover { color: red; }",
        ".row .cell:active { color: red; }",
        ".cell:hover:not(:active) { color: red; }",
    ] {
        let why = refusal(css);
        let selector = css.split(" {").next().expect("a rule");
        assert!(why.contains(selector), "{css:?} refused as {why:?}\n{FIX}");
    }
}

#[test]
fn a_has_rule_refuses_naming_the_rule() {
    let why = refusal(".row:has(.cell) { color: red; }");
    assert!(why.contains(".row:has(.cell)"), "refused as {why:?}\n{FIX}");
}

#[test]
fn a_state_rule_on_the_root_alone_is_answered() {
    // the root is a node and takes the pointer's flags itself; the rule
    // reaches no member
    let (mut doc, _) = page(".row:hover { color: red; }", true, 2);
    assert!(doc.update(viewport()).is_ok(), "{FIX}");
}

#[test]
fn an_ancestor_class_that_resizes_a_member_reaches_its_box() {
    // When
    let ((ours, our_roots), (theirs, their_roots)) =
        themed(":global(.theme) .cell { width: 30px; }");

    // Then
    let expected = cell_boxes(&theirs, &their_roots);
    assert_eq!(
        expected[0].map(|b| b.width),
        Some(30.0),
        "the control's cell took the theme"
    );
    assert_eq!(cell_boxes(&ours, &our_roots), expected, "{FIX}");
}

#[test]
fn an_ancestor_class_that_repaints_a_member_reaches_its_paint() {
    // Given
    let css = ":global(.theme) .cell { background-color: rgb(200 0 0); }";
    let (mut plain, _) = page(css, false, 2);
    plain.update(viewport()).expect("updates");

    // When
    let ((ours, _), (theirs, _)) = themed(css);

    // Then
    assert_ne!(
        scene(&theirs),
        scene(&plain),
        "the control's cell took the theme"
    );
    assert_eq!(scene(&ours), scene(&theirs), "{FIX}");
}

#[test]
fn an_ancestor_class_that_changes_only_a_custom_property_lays_out_each_row_once_and_shows_as_the_control()
 {
    // When: the theme sets a custom property no member's box or paint reads
    let ((ours, our_roots), (theirs, their_roots)) =
        themed(":global(.theme) .cell { --unread: 1px; }");

    // Then: the members' used styles are unchanged, their computed styles
    // are not (the custom property, read by `computed_style`), so each
    // instance takes the new styles and its root is marked
    // (`instance_restyle.rs`): each of the 2 rows' regions is evaluated
    // once, none copied. Before a restyle to equal styles kept the
    // instance's styles (B1, 2026-12-29), a used-style comparison alone
    // decided the mark and this was (0, 0). Boxes and paint are the
    // control's.
    let counts = ours.boxes.region_counts;
    assert_eq!(
        (counts.evaluations, counts.copies),
        (2, 0),
        "each row laid out once again, no more\n{FIX}"
    );
    assert_eq!(
        cell_boxes(&ours, &our_roots),
        cell_boxes(&theirs, &their_roots),
        "{FIX}"
    );
    assert_eq!(scene(&ours), scene(&theirs), "{FIX}");
}

#[cfg(feature = "e712-diag")]
#[test]
fn rows_whose_keys_have_no_compiled_winners_are_each_styled_and_none_kept_to_share() {
    // Given: the test template's keys are hand-written, so each element
    // is cascaded in full and none takes the share table's style
    let (mut doc, _) = page("", true, 3);
    let _ = crate::Document::e712_template_styles_taken();

    // When
    doc.update(viewport()).expect("updates");

    // Then
    assert_eq!(
        crate::Document::e712_template_styles_taken(),
        (3, 0),
        "{FIX}"
    );
    assert_eq!(doc.node_free_template_entries(), 0, "{FIX}");
}
