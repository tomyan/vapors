//! State rules that reach a node-free instance's member through more
//! than one element's state (E712 delta review): refused at mount, by
//! the rule's name, whatever state the elements are in. A rule on the
//! root's state that reaches a member is refused too: a known
//! over-refusal, which falls back to ordinary rows.

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use super::style_tests::{FIX, ROW, SCOPE, element, refusal, refusal_of};

static BAND: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_state.wisp:2",
    scope: Some(SCOPE),
    tag: "div",
    classes: &["x"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

static CELL: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_state.wisp:3",
    classes: &["cell"],
    ..BAND
};

/// `<div class="row"><div class="x"><div class="cell"></div></div></div>`
static BANDED: Template = Template {
    site: "crates/elements/tests/instance_state.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW, &[("sel", 0)]),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&BAND, &[]),
        },
        TemplateNode {
            parent: Some(1),
            kind: element(&CELL, &[]),
        },
    ],
};

#[test]
fn a_rule_reading_two_members_states_apart_is_refused() {
    let why = refusal_of(&BANDED, ".x:hover .cell:not(:hover) { color: red; }");
    assert!(
        why.contains(".x:hover .cell:not(:hover)"),
        "refused as {why:?}\n{FIX}"
    );
}

#[test]
fn a_rule_reading_the_roots_state_and_a_members_is_refused_at_mount() {
    // the pointer is nowhere near the row
    let why = refusal(".row:hover .cell:not(:hover) { color: red; }");
    assert!(
        why.contains(".row:hover .cell:not(:hover)"),
        "refused as {why:?}\n{FIX}"
    );
}

#[test]
fn a_rule_on_the_roots_state_that_reaches_a_member_is_refused_a_known_over_refusal() {
    let why = refusal(".row:hover .cell { color: red; }");
    assert!(
        why.contains(".row:hover .cell"),
        "refused as {why:?}\n{FIX}"
    );
}
