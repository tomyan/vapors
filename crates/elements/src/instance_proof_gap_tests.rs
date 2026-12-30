//! The proof mode's refusal at mount, before the update that reports
//! it: a row whose button member the compact mount refuses (E1) is
//! mounted compact all the same, and focus, Tab and the accessibility
//! reads called on it before the first update do not panic; that update
//! then fails naming the root and the clause.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::instance::{
    Create, RecordBuilder, Template, TemplateElement, TemplateKind, TemplateNode,
};
use vapors_dom::{Dom, Modifiers, NodeId, StyleKey};
use vapors_text::FontSystem;

use super::selected_page::viewport;
use crate::document::Document;
use crate::error::ElementError;
use crate::{AxError, Focus};

const FIX: &str = "a query between the proof mode's compact mount of a refused row and the next update \
    must not panic, and that update must fail naming the clause (instance_mount_compact.rs \
    proof_mount_refusal); reproduce: cargo nextest run -p vapors-elements --features \
    e712-node-free instance::proof_gap_tests";

static ROW: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_proof_gap.wisp:1",
    scope: None,
    tag: "div",
    classes: &["row"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};
static BUTTON: StyleKey = StyleKey {
    site: "crates/elements/tests/instance_proof_gap.wisp:2",
    tag: "button",
    classes: &["cell"],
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

static NODES: [TemplateNode; 2] = [
    TemplateNode {
        parent: None,
        kind: element(&ROW),
    },
    TemplateNode {
        parent: Some(0),
        kind: element(&BUTTON),
    },
];
static BUTTON_ROW: Template = Template {
    site: "crates/elements/tests/instance_proof_gap.wisp",
    nodes: &NODES,
};

/// A proof-mode document holding one button row in its body, not
/// updated; the row's root and its button.
fn mounted() -> (Rc<RefCell<Document>>, NodeId, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    let root = doc.mount_instance(&BUTTON_ROW, RecordBuilder::new(0, 0).finish());
    let body = doc.body();
    doc.append(body, root);
    let button = doc.children(root)[0];
    assert!(
        doc.is_node_free(root),
        "the proof mode mounted the row compact\n{FIX}"
    );
    (Rc::new(RefCell::new(doc)), root, button)
}

#[test]
fn focus_tab_and_the_accessibility_reads_before_the_update_answer_and_the_update_refuses() {
    // Given
    let (doc, _, button) = mounted();

    // When
    let focus = Document::focus(&doc, Some(button));
    let tab = Document::key_pressed(&doc, "Tab", Modifiers::default());
    let tree = doc.borrow().ax_tree().map(|tree| tree.len());
    let taken = doc
        .borrow_mut()
        .take_ax_update()
        .map(|update| update.is_some());
    let updated = doc.borrow_mut().update(viewport()).map(|_| ());

    // Then
    // no update has run: focus waits for one, Tab is handled with no
    // element to move to, and the accessibility reads refuse
    assert_eq!(focus, Focus::Pending, "focus\n{FIX}");
    assert!(tab, "Tab is handled\n{FIX}");
    assert_eq!(tree, Err(AxError::NotUpdated), "ax_tree\n{FIX}");
    assert_eq!(taken, Err(AxError::NotUpdated), "take_ax_update\n{FIX}");
    let Err(errors) = updated else {
        panic!("the update laid out the refused row\n{FIX}");
    };
    let names = |error: &ElementError| matches!(error, ElementError::Refused(text) if text.contains("<button>") && text.contains("refused at mount"));
    assert!(
        errors.iter().any(names),
        "no refusal names the clause: {errors:?}\n{FIX}"
    );
}
