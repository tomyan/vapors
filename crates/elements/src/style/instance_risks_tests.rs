//! The risk judge's refusals for a member that is a control or can take
//! focus, called directly: no compact row holds such a member (E1 and
//! the member-attribute clause refuse it at mount), so this keeps the
//! defence exercised.

use vapors_css::ast::Stylesheet;
use vapors_css::tree::Tree;
use vapors_dom::StyleKey;

use super::InstanceRisks;

const FIX: &str = "the risk judge must refuse a rule testing any state an interactive member could take \
    (style/instance_risks.rs Taken::Every); reproduce: cargo nextest run -p vapors-elements \
    style::instance_risks::tests";

static BUTTON: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_risks.wisp:2",
    scope: None,
    tag: "button",
    classes: &["cell"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

/// A `div.cell#x` member: an id only an attribute gives a member.
static NAMED: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_risks.wisp:3",
    tag: "div",
    attributes: &[("id", "x")],
    ..BUTTON
};

/// The judge's refusal of `css` for a `button.cell` under a row, taken
/// as interactive or not.
fn refusal(css: &str, interactive: bool) -> Option<String> {
    refusal_of(&BUTTON, css, interactive)
}

/// The judge's refusal of `css` for a member of `key` (its tag, the
/// class `cell` and the key's id, if any) under a row.
fn refusal_of(key: &'static StyleKey, css: &str, interactive: bool) -> Option<String> {
    let sheet: Stylesheet = vapors_css::parse(css).expect("parses");
    let risks = InstanceRisks::default().with(&sheet);
    let mut tree = Tree::new("div");
    let root = tree.root();
    tree.add_class(root, "row");
    let cell = tree.append(root, key.tag);
    tree.add_class(cell, "cell");
    if let Some((_, id)) = key.attributes.iter().find(|(name, _)| *name == "id") {
        tree.set_id(cell, id);
    }
    risks.refusal(&tree.node(cell), key, interactive)
}

#[test]
fn a_rule_on_a_state_only_an_interactive_member_takes_is_refused_for_one() {
    for rule in ["button.cell:disabled", ".row .cell:focus"] {
        // When
        let css = format!("{rule} {{ color: red; }}");
        let interactive = refusal(&css, true);
        let plain = refusal(&css, false);

        // Then: only the interactive member's probe meets it
        let named = interactive.unwrap_or_default();
        assert!(
            named.contains(&format!("`{rule}`")),
            "{rule}: refused as {named:?}\n{FIX}"
        );
        assert_eq!(
            plain, None,
            "{rule}: a member taking pointer states alone\n{FIX}"
        );
    }
}

#[test]
fn a_rule_reaching_a_member_by_its_id_is_refused_and_one_naming_another_id_is_not() {
    // When
    let named = refusal_of(&NAMED, "#x:hover { color: red; }", false);
    let other = refusal_of(&NAMED, "#y:hover { color: red; }", false);

    // Then
    let named = named.unwrap_or_default();
    assert!(named.contains("`#x:hover`"), "refused as {named:?}\n{FIX}");
    assert_eq!(other, None, "a rule naming another id\n{FIX}");
}
