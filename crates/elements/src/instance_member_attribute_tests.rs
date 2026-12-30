//! A template whose member key carries an attribute mounts ordinary
//! with selection on: focus and Tab order read a member's `tabindex`,
//! and the accessibility walks its `role`, through paths that need a
//! node (`focus_style.rs` `chain_styles`, `a11y_title.rs`). Pins the clause
//! beside the tag clause, as the tag allowlist is pinned; in the proof
//! mode, which has no fallback, such a row fails the update instead. Red
//! until the mount judges member attributes.

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{Dom, StyleKey};
use vapors_text::FontSystem;

#[cfg(feature = "e712-node-free")]
use super::selected_page::viewport;
use crate::document::Document;
#[cfg(feature = "e712-node-free")]
use crate::error::ElementError;

const FIX: &str = "a template whose member key carries an attribute must mount ordinary with selection on, \
    and fail the update naming the attribute in the proof mode (the mount judgement, \
    instance_mount_compact.rs, beside the tag clause); reproduce: cargo nextest run -p \
    vapors-elements --features e712-node-free instance::member_attribute_tests";

static ROW: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_member_attribute.wisp:1",
    scope: None,
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};
static TABBABLE: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_member_attribute.wisp:2",
    classes: &["cell"],
    attributes: &[("tabindex", "0")],
    ..ROW
};
static PLAIN: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_member_attribute.wisp:4",
    classes: &["cell"],
    ..ROW
};
static WITH_ROLE: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_member_attribute.wisp:3",
    classes: &["cell"],
    attributes: &[("role", "button")],
    ..ROW
};

const fn element(key: &'static StyleKey) -> TemplateKind {
    TemplateKind::Element(TemplateElement {
        key,
        create: Create::Keyed,
        hover_fill: false,
        region_root: false,
        bound: &[],
        toggles: &[],
    })
}

const fn row_holding(member: &'static StyleKey) -> [TemplateNode; 2] {
    [
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(member),
        },
    ]
}

static TABBABLE_NODES: [TemplateNode; 2] = row_holding(&TABBABLE);
static WITH_ROLE_NODES: [TemplateNode; 2] = row_holding(&WITH_ROLE);
static PLAIN_NODES: [TemplateNode; 2] = row_holding(&PLAIN);
static TABBABLE_ROW: Template = Template {
    site: "crates/elements/tests/instance_member_attribute.wisp",
    nodes: &TABBABLE_NODES,
};
static WITH_ROLE_ROW: Template = Template {
    site: "crates/elements/tests/instance_member_attribute.wisp",
    nodes: &WITH_ROLE_NODES,
};
/// The same row with no attribute on its member: the control.
static PLAIN_ROW: Template = Template {
    site: "crates/elements/tests/instance_member_attribute.wisp",
    nodes: &PLAIN_NODES,
};

/// A document with selection on (or, with `proof`, the proof mode), one
/// row of `template` mounted in its body; the row's root.
fn mounted(template: &'static Template, proof: bool) -> (Document, vapors_dom::NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    if proof {
        #[cfg(feature = "e712-node-free")]
        doc.set_node_free_proof(true);
    } else {
        doc.select_compact(true);
    }
    let root = doc.mount_instance(template, RecordBuilder::new(0, 0).finish());
    let body = doc.body();
    doc.append(body, root);
    (doc, root)
}

/// The control, then one row of `template` with selection on: the
/// control mounts compact, and `template`'s row ordinary, counted as
/// refused at mount, so only the attribute can make the difference.
fn assert_mounts_ordinary(template: &'static Template) {
    // Given: the same row with no attribute mounts compact
    let (control, root) = mounted(&PLAIN_ROW, false);
    let counts = control.compact_counts();
    assert!(
        control.is_node_free(root),
        "the control row did not mount compact\n{FIX}"
    );
    assert_eq!(
        (counts.mounted, counts.refused_mount),
        (1, 0),
        "the control\n{FIX}"
    );

    // When
    let (doc, root) = mounted(template, false);

    // Then
    let counts = doc.compact_counts();
    assert!(!doc.is_node_free(root), "the row mounted compact\n{FIX}");
    assert_eq!(
        (counts.mounted, counts.refused_mount, counts.instances),
        (0, 1, 1),
        "{FIX}"
    );
}

/// The control, then one row of `template` in the proof mode, which
/// mounts every row compact and has no fallback: the control lays out,
/// and `template`'s row fails its first update with a refusal naming
/// `attribute` as a word.
///
/// The attribute clause cannot be told apart from another refusal by
/// identity today: every refusal is an `ElementError::Refused` holding
/// text, with no clause or root it came from. The tabindex row already
/// fails this update through the `:focus-visible` risk
/// (`style/instance_risks.rs`), whose text does not name tabindex, so the
/// name in the text is what tells the two apart, and that pin is red on
/// the text alone.
#[cfg(feature = "e712-node-free")]
fn assert_proof_refuses(template: &'static Template, attribute: &str) {
    // Given: the same row with no attribute lays out
    let (mut control, _) = mounted(&PLAIN_ROW, true);
    control
        .update(viewport())
        .expect("the control row lays out in the proof mode");

    // When
    let (mut doc, _) = mounted(template, true);
    let updated = doc.update(viewport()).map(|_| ());

    // Then
    let Err(errors) = updated else {
        panic!("the proof mode laid out a row whose member carries {attribute}\n{FIX}");
    };
    let names = |error: &ElementError| matches!(error, ElementError::Refused(text) if names_word(text, attribute));
    assert!(
        errors.iter().any(names),
        "no refusal names {attribute}: {errors:?}\n{FIX}"
    );
}

/// Whether `word` stands in `text` as a word: no letter, digit, `-` or
/// `_` on either side.
#[cfg(feature = "e712-node-free")]
fn names_word(text: &str, word: &str) -> bool {
    let joins = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(joins) && !after.is_some_and(joins)
    })
}

#[test]
fn a_template_whose_member_carries_tabindex_mounts_ordinary() {
    assert_mounts_ordinary(&TABBABLE_ROW);
}

#[test]
fn a_template_whose_member_carries_role_mounts_ordinary() {
    assert_mounts_ordinary(&WITH_ROLE_ROW);
}

#[cfg(feature = "e712-node-free")]
#[test]
fn a_template_whose_member_carries_tabindex_fails_the_update_in_the_proof_mode() {
    assert_proof_refuses(&TABBABLE_ROW, "tabindex");
}

#[cfg(feature = "e712-node-free")]
#[test]
fn a_template_whose_member_carries_role_fails_the_update_in_the_proof_mode() {
    assert_proof_refuses(&WITH_ROLE_ROW, "role");
}
