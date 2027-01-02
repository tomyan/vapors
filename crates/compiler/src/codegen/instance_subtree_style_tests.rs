//! Which rules of a component's sheet keep a subtree node by node: one
//! testing `:hover` or `:active`, or holding `:has()`, whose subject
//! could be an element of the subtree by tag and class.

use super::super::instance_subtrees::subtrees;
use super::risks;

const FIX: &str = "see crates/compiler/src/codegen/instance_subtree_style.rs; reproduce: cargo nextest run -p vapors-compiler instance_subtree_style";

/// A row of three cells beside a listener, with `style` as its sheet.
fn row(style: &str) -> String {
    format!(
        "<script>let go = || {{}};\nlet on = true;</script><style>{style}</style>\
         <div class=\"row\" class:on={{on}}><div class=\"cell a\"><span class=\"k\">x</span></div>\
         <div class=\"cell b\"><span class=\"v\">y</span></div>\
         <div class=\"cell c\"><b>z</b></div><button onclick={{go}}>x</button></div>"
    )
}

/// How many subtrees `text` selects.
fn selected(text: &str) -> usize {
    let component = crate::parse_str("row.wisp", text).expect("parses");
    let risks = risks(component.style.as_ref());
    subtrees(&component.template, &|_| false, &risks).len()
}

#[test]
fn rules_that_test_no_state_reach_no_subtree() {
    // Given: the row's class, a sibling and a hover on the row itself
    let style = ".row.on .cell { color: red; } .cell + .cell .k { color: blue; } .row:hover { color: green; }";

    // When
    let found = selected(&row(style));

    // Then
    assert_eq!(found, 3, "{FIX}");
}

#[test]
fn a_hover_rule_reaching_a_cell_keeps_that_cell_node_by_node() {
    // Given: the row's hover styles each `.k`, in the first cell only
    let style = ".row:hover .k { color: red; }";

    // When
    let found = selected(&row(style));

    // Then
    assert_eq!(found, 2, "{FIX}");
}

#[test]
fn active_and_has_rules_reach_as_hover_does() {
    // Given: a subject by tag, one by class, one inside `:is()`
    let cases = [
        (".row:active b { color: red; }", 2),
        (".row:has(.v) .cell { color: red; }", 0),
        (".row :is(.cell:hover) { color: red; }", 0),
    ];

    for (style, expected) in cases {
        // When
        let found = selected(&row(style));

        // Then
        assert_eq!(found, expected, "{style}\n{FIX}");
    }
}

#[test]
fn a_subject_naming_a_class_no_element_holds_reaches_nothing() {
    // Given
    let style = ".row:hover .missing { color: red; }";

    // When
    let found = selected(&row(style));

    // Then
    assert_eq!(found, 3, "{FIX}");
}
