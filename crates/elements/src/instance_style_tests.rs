//! A node-free instance's members against the same template mounted
//! node by node: the styles the proof mode cannot answer and refuses,
//! and the root's restyle that must reach the members' boxes and paint.

#[cfg(feature = "e712-node-free")]
use super::test_page::refusal;
use super::test_page::{FIX, cell_boxes, page, scene, themed, viewport};

// proof mode only (N1 T17): asserts a refusal that fails the update,
// where selection makes the row ordinary
#[cfg(feature = "e712-node-free")]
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

// proof mode only (N1 T17): asserts a refusal that fails the update,
// where selection makes the row ordinary
#[cfg(feature = "e712-node-free")]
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
fn a_custom_property_change_alone_on_rows_not_deferred_evaluates_no_region_and_is_computed() {
    // When: the theme sets a custom property no member's box or paint
    // reads, on 2 rows, too few for a list, so none is deferred
    let ((ours, our_roots), (theirs, their_roots)) =
        themed(":global(.theme) .cell { --unread: 1px; }");

    // Then: the members' used styles are unchanged, their computed styles
    // are not, so each instance takes the new styles without a mark: only
    // a deferred row's record needs one (`instance_restyle.rs`; the
    // deferred case is `row_defer_node_free_custom_tests.rs`). No region
    // is evaluated or copied, `computed_style` answers the new property,
    // and boxes and paint are the control's.
    let counts = ours.boxes.region_counts;
    assert_eq!(
        (counts.evaluations, counts.copies),
        (0, 0),
        "no row laid out again\n{FIX}"
    );
    let cell = ours.children(our_roots[1])[0];
    let computed = ours.computed_style(cell).expect("the cell is styled");
    assert!(
        computed.custom("--unread").is_some(),
        "computed_style answers the new custom property\n{FIX}"
    );
    assert_eq!(
        cell_boxes(&ours, &our_roots),
        cell_boxes(&theirs, &their_roots),
        "{FIX}"
    );
    assert_eq!(scene(&ours), scene(&theirs), "{FIX}");
}

// reads the gated probe and diagnostics (N1 T17)
#[cfg(all(feature = "e712-node-free", feature = "e712-diag"))]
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

// reads the gated probe (N1 T17)
#[cfg(feature = "e712-node-free")]
#[test]
fn the_element_inputs_probe_answers_for_a_node_free_instance_and_refuses_an_ordinary_one() {
    // Given: a page of node-free rows and one of rows built node by node
    let (mut free, free_roots) = page("", true, 2);
    let (mut ordinary, ordinary_roots) = page("", false, 2);
    for doc in [&mut free, &mut ordinary] {
        doc.update(viewport()).expect("updates");
    }

    // When: each asked what its first row's cell is styled from
    let answered = free.instance_element_inputs(free_roots[0], 1);
    let refused = ordinary.instance_element_inputs(ordinary_roots[0], 1);

    // Then: the ordinary instance has no template styles to answer from
    assert!(answered.is_some(), "the node-free cell's inputs\n{FIX}");
    assert_eq!(refused, None, "an ordinary instance's inputs\n{FIX}");
}
