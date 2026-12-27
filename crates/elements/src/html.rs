//! The tree read back as HTML, for tests: the same shape as
//! `RecordingDom::to_html` (sorted attributes, no escaping), so a test
//! can hold the two `Dom` implementations to one answer.

use std::fmt::Write;

use vapors_dom::NodeId;

use crate::document::Document;
use crate::dom_keyed::instance::queries::Resolved;

impl Document {
    /// The children of `node` as HTML: tags, sorted attributes and text,
    /// with no escaping (it is for assertions, not browsers). A node-free
    /// instance's descendants are written as their nodes would be
    /// (`instance_queries.rs`).
    #[must_use]
    pub fn inner_html(&self, node: NodeId) -> String {
        let mut out = String::new();
        for child in self.children(node) {
            self.write_html(&mut out, child);
        }
        out
    }

    fn write_html(&self, out: &mut String, node: NodeId) {
        let Some(tag) = self.tag(node) else {
            out.push_str(self.text(node).expect("a node is an element or a text"));
            return;
        };
        let _ = write!(out, "<{tag}");
        for (name, value) in self.sorted_attributes(node) {
            let _ = write!(out, " {name}=\"{value}\"");
        }
        out.push('>');
        for child in self.children(node) {
            self.write_html(out, child);
        }
        let _ = write!(out, "</{tag}>");
    }

    /// `node`'s attributes in name order.
    fn sorted_attributes(&self, node: NodeId) -> Vec<(&str, &str)> {
        match self.resolve(node, "inner_html") {
            Resolved::Node(found) => found
                .element()
                .map_or_else(Vec::new, |e| e.attributes.iter().collect()),
            Resolved::Reserved(descendant) => descendant.attributes(),
        }
    }
}
