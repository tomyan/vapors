//! What reaches a node-free member past the rules' cheap subject test
//! (`style/instance_risks.rs` `may_match`): a toggled class, a tag and a
//! scope in any case, each refused naming the rule, as the full match
//! would find it. A member with an id, or a control member with a form
//! state, is refused at mount first (its attribute, or its tag, E1), so
//! the proof mode names that clause, as production decides at mount; the
//! risk judge's id and form-state refusals stay as a defence no mount
//! reaches.

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use super::test_page::{
    FIX, ROW, SCOPE, element, page_of, record, refusal_of, refusal_with, viewport,
};
use crate::error::ElementError;

const fn cell(
    tag: &'static str,
    toggles: &'static [&'static str],
    attributes: &'static [(&'static str, &'static str)],
) -> StyleKey {
    StyleKey {
        site: "crates/elements/tests/instance_risk.wisp:2",
        scope: Some(SCOPE),
        tag,
        classes: &["cell"],
        toggles,
        attributes,
        style: None,
        bound: &[],
        winners: vapors_dom::Winners::Unanalysed,
    }
}

/// A template of the row and one cell of `key`, its toggles `toggles`.
macro_rules! row_of {
    ($key:expr, $toggles:expr) => {
        Template {
            site: "crates/elements/tests/instance_risk.wisp",
            nodes: &[
                TemplateNode {
                    parent: None,
                    kind: element(&ROW, &[("sel", 0)]),
                },
                TemplateNode {
                    parent: Some(0),
                    kind: element($key, $toggles),
                },
            ],
        }
    };
}

static NAMED: StyleKey = cell("div", &[], &[("id", "x")]);
static TOGGLED: StyleKey = cell("div", &["on"], &[]);
static DISABLED: StyleKey = cell("button", &[], &[("disabled", "")]);
static PLAIN: StyleKey = cell("div", &[], &[]);
static TWICE_NAMED: StyleKey = cell("div", &[], &[("id", "x"), ("id", "y")]);
static NAMED_ROW: Template = row_of!(&NAMED, &[]);
static TOGGLED_ROW: Template = row_of!(&TOGGLED, &[("on", 1)]);
static DISABLED_ROW: Template = row_of!(&DISABLED, &[]);
static TWICE_NAMED_ROW: Template = row_of!(&TWICE_NAMED, &[]);
static PLAIN_ROW: Template = row_of!(&PLAIN, &[]);

/// The refusal of `css` names `rule`.
fn names(why: &str, rule: &str) {
    assert!(
        why.contains(&format!("`{rule}`")),
        "refused as {why:?}, not naming `{rule}`\n{FIX}"
    );
}

#[test]
fn a_member_named_by_its_id_is_refused_at_mount_before_its_rule() {
    let why = refusal_of(&NAMED_ROW, "#x:hover { color: red; }");
    assert!(
        why.contains("refused at mount: its member <div> carries the attribute id"),
        "refused as {why:?}\n{FIX}"
    );
}

#[test]
fn a_member_reached_by_a_class_it_toggles_on_is_refused() {
    let on = record(&[false, true]);
    names(
        &refusal_with(&TOGGLED_ROW, &on, ".on:hover { color: red; }"),
        ".on:hover",
    );
}

/// The parser lowercases a type selector, so this pins the answer, not
/// the subject test's own case-blind compare.
#[test]
fn a_member_reached_by_its_tag_in_any_case_is_refused() {
    names(
        &refusal_of(&PLAIN_ROW, "DIV.cell:hover { color: red; }"),
        "DIV.cell:hover",
    );
}

#[test]
fn a_member_reached_by_its_scope_in_another_case_is_refused() {
    let rule = ".cell[data-wisp=\"VAPORS-ELEMENTS/TESTS/INSTANCE_STYLE.WISP\" i]:hover";
    names(
        &refusal_of(&PLAIN_ROW, &format!("{rule} {{ color: red; }}")),
        rule,
    );
}

#[test]
fn a_control_member_with_a_form_state_rule_is_refused_at_mount_before_its_rule() {
    let why = refusal_of(
        &DISABLED_ROW,
        "button.cell { display: block; } button:disabled { color: red; }",
    );
    assert!(
        why.contains(
            "refused at mount: its element <button> has a tag a compact row does not hold"
        ),
        "refused as {why:?}\n{FIX}"
    );
}

#[test]
fn a_rule_added_after_a_member_was_probed_is_still_refused() {
    // Given: rows probed against sheets no rule of which reaches them
    let (mut doc, _) = page_of(&PLAIN_ROW, ".cell { color: blue; }", true, 2);
    doc.update(viewport()).expect("nothing refused yet");

    // When: a sheet adds a rule on the members' hover
    doc.add_stylesheet("late", ".cell:hover { color: red; }")
        .expect("added");

    // Then
    let Err(errors) = doc.update(viewport()) else {
        panic!("the page updated with the rule added\n{FIX}");
    };
    let named = |error: &ElementError| matches!(error, ElementError::Refused(why) if why.contains("`.cell:hover`"));
    assert!(errors.iter().any(named), "refused as {errors:?}\n{FIX}");
}

#[test]
fn a_member_key_of_a_shape_a_node_would_refuse_is_refused_at_mount() {
    let why = refusal_of(&TWICE_NAMED_ROW, "");
    assert!(
        why.starts_with("create_keyed_element: the StyleKey of <div>"),
        "refused as {why:?}\n{FIX}"
    );
}
