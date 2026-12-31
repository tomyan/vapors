//! The proof mode at mount: it mounts every row compact, and a row that
//! fails a clause production judges at mount fails its next update,
//! naming the first clause in production's order (`mounts_compact_for`):
//! a tag (E1) or a member's attribute, right-to-left text in a literal
//! (E9), the nodes' order, then right-to-left text in a record hole (E9).

use vapors_dom::instance::{Template, TemplateKind, TemplateNode};

use super::mount_page::{
    CELL, FIX, HEBREW, HEBREW_ROW, HOLE_ROW, ROW, element, key, mount, record, row_template,
    viewport,
};
use crate::document::Document;
use crate::error::ElementError;

static BUTTON: vapors_dom::StyleKey = key("button", &["cell"]);
/// A button member holding Hebrew text: E1 and E9 both fail.
static BUTTON_HEBREW_ROW: Template = row_template!(&BUTTON, TemplateKind::Literal(HEBREW));
/// The second member's child listed after a later sibling of its parent.
static OUT_OF_ORDER_ROW: Template = Template {
    site: "crates/elements/tests/instance_mount_proof.wisp",
    nodes: &[
        TemplateNode {
            parent: None,
            kind: element(&ROW),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
        TemplateNode {
            parent: Some(0),
            kind: element(&CELL),
        },
        TemplateNode {
            parent: Some(1),
            kind: element(&CELL),
        },
    ],
};

/// The refusals of the first update of a proof-mode page holding one row
/// of `template` with a hole showing `text`, as `Debug` shows them.
fn proof_refusals(template: &'static Template, text: &str) -> String {
    let mut doc = Document::new(vapors_text::FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    let root = mount(&mut doc, template, record(text));
    assert!(
        doc.is_node_free(root),
        "the proof mode mounted the row compact\n{FIX}"
    );
    let errors: Vec<ElementError> = doc.update(viewport()).err().unwrap_or_default();
    format!("{errors:?}")
}

#[test]
fn a_row_failing_a_mount_clause_fails_the_proof_modes_update_naming_it() {
    let cases: [(&str, &'static Template, &str, &str); 4] = [
        (
            "Hebrew literal",
            &HEBREW_ROW,
            "",
            "refused at mount: a literal holds right-to-left text (E9)",
        ),
        (
            "Hebrew hole",
            &HOLE_ROW,
            HEBREW,
            "refused at mount: a record hole holds right-to-left text (E9)",
        ),
        (
            "out of order",
            &OUT_OF_ORDER_ROW,
            "",
            "refused at mount: its nodes are not listed in document order",
        ),
        (
            "E1 before E9",
            &BUTTON_HEBREW_ROW,
            "",
            "refused at mount: its element <button> has a tag",
        ),
    ];
    for (case, template, text, clause) in cases {
        // When
        let refusals = proof_refusals(template, text);

        // Then
        assert!(
            refusals.contains(clause),
            "{case}: refused as {refusals}\n{FIX}"
        );
    }
}
