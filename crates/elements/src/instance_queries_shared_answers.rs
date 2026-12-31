//! What a row of the shared-text page (`instance_queries_shared_page.rs`)
//! answers, read alike from a compact row and an ordinary one.

use vapors_dom::NodeId;

use super::shared_page::{ELEMENTS, FIX};
use crate::document::Document;
use crate::dom_keyed::instance::queries::Resolved;

/// The row at `root`'s elements, in template order: the root, the cell,
/// the plain member.
pub(super) fn elements(doc: &Document, root: NodeId) -> Vec<NodeId> {
    let mut found = vec![root];
    found.extend(doc.children(root));
    assert_eq!(found.len(), ELEMENTS, "the row's elements\n{FIX}");
    found
}

/// Every attribute `node` holds, in name order, as the document
/// answers them.
fn held(doc: &Document, node: NodeId) -> Vec<(String, String)> {
    let own = |(name, text): (&str, &str)| (name.to_owned(), text.to_owned());
    match doc.resolve(node, "the shared-text tests") {
        Resolved::Node(found) => {
            let element = found.element().expect("an element");
            element.attributes.iter().map(own).collect()
        }
        Resolved::Reserved(member) => member.attributes().into_iter().map(own).collect(),
    }
}

/// Every answer the row at `root` gives: each element's attributes in
/// order, and each read by name, with two names no element holds.
pub(super) fn answers(doc: &Document, root: NodeId) -> Vec<String> {
    const ASKED: [&str; 8] = [
        vapors_dom::SCOPE_ATTRIBUTE,
        "class",
        "style",
        "role",
        "aria-label",
        "title",
        "id",
        "",
    ];
    let mut out = Vec::new();
    for node in elements(doc, root) {
        out.push(format!("{:?}", held(doc, node)));
        out.extend(ASKED.map(|name| format!("{name}={:?}", doc.attribute(node, name))));
    }
    out
}
