//! Writing an element's attribute, for `Dom::set_attribute` and for the
//! calls that build an attribute's text themselves (a class directive,
//! a style binding; `dom_impl.rs`), and reaching an element to write to.

use vapors_dom::instance::{Record, TemplateElement};
use vapors_dom::{BoundProperty, BoundValue, NodeId};

use crate::document::Document;
use crate::dom_impl::insert_marked::InsertMarks;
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
        self.write_attribute_marked(node, name, value, InsertMarks::Restyle);
    }

    /// A template element's `style:` bindings and `class:` toggles from
    /// `record`, written to `node` as `marks` says.
    pub(crate) fn write_bindings(
        &mut self,
        node: NodeId,
        (element, record): (&TemplateElement, &Record),
        marks: InsertMarks,
    ) {
        for &(property, slot) in element.bound {
            self.write_bound_style(node, (property, record.bound(slot)), marks);
        }
        if !element.toggles.is_empty() {
            let toggles: Vec<(&str, bool)> = (element.toggles.iter())
                .map(|&(class, slot)| (class, record.toggle(slot)))
                .collect();
            self.write_toggles(node, &toggles, marks);
        }
    }

    /// The text of `toggles` on `node`'s classes, written as `marks` says.
    pub(crate) fn write_toggles(
        &mut self,
        node: NodeId,
        toggles: &[(&str, bool)],
        marks: InsertMarks,
    ) {
        match self.toggled_class(node, toggles) {
            Ok(Some(class)) => self.write_attribute_marked(node, "class", class, marks),
            Ok(None) => {}
            Err(refusal) => self.refuse(node, format!("toggle_classes: {refusal}")),
        }
    }

    /// `node`'s style text with `property` bound to `value`, written as
    /// `marks` says.
    pub(crate) fn write_bound_style(
        &mut self,
        node: NodeId,
        (property, value): (BoundProperty, BoundValue),
        marks: InsertMarks,
    ) {
        match self.bound_style(node, property, value) {
            Ok(Some(style)) => self.write_attribute_marked(node, "style", style, marks),
            Ok(None) => {}
            Err(refusal) => self.refuse(node, format!("bind_style: {refusal}")),
        }
    }

    /// As `write_attribute_text`; for a seeded member
    /// (`InsertMarks::Seeded`, `instance_seed.rs`) without the restyle
    /// mark alone, as its kept styles were computed from the same texts.
    /// Every other effect stays: the change noted, the attribute set, the
    /// box marked, the mirror's index touched, a field's editor followed.
    fn write_attribute_marked(
        &mut self,
        node: NodeId,
        name: &str,
        value: String,
        marks: InsertMarks,
    ) {
        self.note_change();
        let attributes = &mut self.element_mut(node, "set_attribute").attributes;
        attributes.set(name, value);
        if marks == InsertMarks::Restyle {
            self.mark_changed(node);
        }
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
