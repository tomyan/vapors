//! A removal walks its subtree in node lists the document keeps between
//! removals: after the first, a removal makes none of its own.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::check::walk_lists;
use crate::document::Document;

/// `div > (div > (text, span), text)` under body.
fn subtree(doc: &mut Document) -> NodeId {
    let body = doc.body();
    let [root, inner, span] = ["div", "div", "span"].map(|tag| doc.create_element(tag));
    let [first, last] = ["a", "b"].map(|text| doc.create_text(text));
    for (parent, child) in [
        (body, root),
        (root, inner),
        (inner, first),
        (inner, span),
        (root, last),
    ] {
        doc.append(parent, child);
    }
    root
}

#[test]
fn a_removal_after_the_first_makes_no_node_list_for_its_subtree() {
    // Given: one subtree removed already
    let mut doc = Document::new(FontSystem::bundle_only());
    let first = subtree(&mut doc);
    doc.remove(first);
    let second = subtree(&mut doc);

    // When
    let made = walk_lists();
    doc.remove(second);

    // Then
    assert_eq!(
        walk_lists() - made,
        0,
        "Document::remove made a node list for its subtree walk"
    );
}
