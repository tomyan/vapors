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

/// The judge's refusal of `css` for a `button.cell` under a row, taken
/// as interactive or not.
fn refusal(css: &str, interactive: bool) -> Option<String> {
    let sheet: Stylesheet = vapors_css::parse(css).expect("parses");
    let risks = InstanceRisks::default().with(&sheet);
    let mut tree = Tree::new("div");
    let root = tree.root();
    tree.add_class(root, "row");
    let cell = tree.append(root, "button");
    tree.add_class(cell, "cell");
    risks.refusal(&tree.node(cell), &BUTTON, interactive)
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
