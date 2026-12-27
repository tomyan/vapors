//! What reaches a node-free member past the rules' cheap subject test
//! (`style/instance_risks.rs` `may_match`): an id, a toggled class, a
//! tag and a scope in any case; and a form state on a control member.
//! Each is refused naming the rule, as the full match would find it.

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use super::test_page::{FIX, ROW, SCOPE, element, record, refusal_of, refusal_with};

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
static NAMED_ROW: Template = row_of!(&NAMED, &[]);
static TOGGLED_ROW: Template = row_of!(&TOGGLED, &[("on", 1)]);
static DISABLED_ROW: Template = row_of!(&DISABLED, &[]);

/// The refusal of `css` names `rule`.
fn names(why: &str, rule: &str) {
    assert!(
        why.contains(&format!("`{rule}`")),
        "refused as {why:?}, not naming `{rule}`\n{FIX}"
    );
}

#[test]
fn a_member_named_by_its_id_is_refused() {
    names(
        &refusal_of(&NAMED_ROW, "#x:hover { color: red; }"),
        "#x:hover",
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

#[test]
fn a_member_reached_by_its_tag_in_any_case_is_refused() {
    names(
        &refusal_of(&NAMED_ROW, "DIV.cell:hover { color: red; }"),
        "DIV.cell:hover",
    );
}

#[test]
fn a_member_reached_by_its_scope_in_another_case_is_refused() {
    let rule = ".cell[data-wisp=\"VAPORS-ELEMENTS/TESTS/INSTANCE_STYLE.WISP\" i]:hover";
    names(
        &refusal_of(&NAMED_ROW, &format!("{rule} {{ color: red; }}")),
        rule,
    );
}

#[test]
fn a_form_state_on_a_control_member_is_refused() {
    // a disabled button takes no focus, so no focus rule reaches it
    names(
        &refusal_of(
            &DISABLED_ROW,
            "button.cell { display: block; } button:disabled { color: red; }",
        ),
        "button:disabled",
    );
}
