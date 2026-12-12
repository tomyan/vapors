//! Writing an element's attribute, for `Dom::set_attribute` and for the
//! calls that build an attribute's text themselves (a class directive,
//! a style binding; `dom_impl.rs`), and reaching an element to write to.

use vapors_dom::NodeId;

use crate::document::Document;
use crate::node::{Element, Kind};

impl Document {
    /// Writes the attribute and marks what follows it.
    pub(crate) fn write_attribute(&mut self, node: NodeId, name: &str, value: &str) {
        self.write_attribute_text(node, name, value.to_owned());
    }

    /// As `write_attribute`, taking the text: a caller that built it
    /// (a class directive, a style binding) hands it over uncopied, and
    /// an attribute the element has already keeps its name.
    pub(crate) fn write_attribute_text(&mut self, node: NodeId, name: &str, value: String) {
        self.note_change();
        let attributes = &mut self.element_mut(node, "set_attribute").attributes;
        match attributes.get_mut(name) {
            Some(held) => *held = value,
            None => {
                attributes.insert(name.to_owned(), value);
            }
        }
        self.mark_changed(node);
        self.boxes.marks.mark(node);
        if crate::a11y_mirror_index::INDEXED.contains(&name) {
            self.ax.touch_indexed(node);
        }
        // a text field's editor follows its `value` attribute until the
        // field is edited, as the DOM's value does (E6a); a number
        // field's shown text also follows `step`, `min` and `max`
        self.editor_from_text(node);
    }

    pub(crate) fn element_mut(&mut self, node: NodeId, call: &str) -> &mut Element {
        match &mut self.arena.get_mut(node, call).kind {
            Kind::Element(element) => element,
            Kind::Text(text) => {
                panic!("{call}: {node:?} is a text node ({text:?}), not an element")
            }
        }
    }
}
