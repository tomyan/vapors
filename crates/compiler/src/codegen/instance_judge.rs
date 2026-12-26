//! Whether a component compiles to one shared template plus one record
//! per instance (E712), and the record's slots: a single root element
//! whose whole subtree is plain elements and text, each value a bare
//! name. Anything else keeps today's code, with the first refusal's
//! reason. Codegen then checks that no name reads as a signal here and
//! rustc that each name's type is sealed (`instance_emit.rs`).

use super::attribute_kind::{AttributeKind, kind};
use crate::ast::{AttrValue, Attribute, Document, Element, Node, Part};

/// One value an instance's record holds, at its template node (nodes
/// numbered in creation order, the root 0, text parts their own nodes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    /// A `{name}` text hole.
    Text { node: usize, name: String },
    /// A `style:property={name}` binding.
    Bound {
        node: usize,
        property: String,
        name: String,
    },
    /// A `class:name={name}` toggle.
    Toggle {
        node: usize,
        class: String,
        name: String,
    },
}

/// Why a template is not instanceable, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) reason: &'static str,
    pub(crate) offset: usize,
}

/// Tags whose element needs nothing of its own beyond style, box and
/// text: no focus, activation, role, form state or replaced content.
const PLAIN_TAGS: [&str; 10] = [
    "div", "span", "p", "b", "i", "em", "strong", "small", "code", "s",
];

/// The record's slots of an instanceable `template`, or why it is not.
pub(crate) fn judge(template: &Document) -> Result<Vec<Slot>, Refusal> {
    if let Some(window) = &template.window {
        return Err(refuse("window", window.offset));
    }
    let [Node::Element(root)] = template.children.as_slice() else {
        let offset = template.children.first().map_or(0, offset_of);
        return Err(refuse("one root element", offset));
    };
    let mut walk = Walk::default();
    walk.element(root)?;
    Ok(walk.slots)
}

/// The judge's walk: the next node's number and the slots so far.
#[derive(Default)]
struct Walk {
    next: usize,
    slots: Vec<Slot>,
}

impl Walk {
    fn element(&mut self, element: &Element) -> Result<(), Refusal> {
        if !PLAIN_TAGS.contains(&element.tag.as_str()) {
            return Err(refuse("tag", element.offset));
        }
        let node = self.take();
        for attribute in element.attributes.iter() {
            self.attribute(node, attribute)?;
        }
        element
            .children
            .iter()
            .try_for_each(|child| self.child(child))
    }

    fn attribute(&mut self, node: usize, attribute: &Attribute) -> Result<(), Refusal> {
        let at = attribute.offset;
        let slot = match kind(attribute) {
            AttributeKind::Class | AttributeKind::Style => return Ok(()),
            AttributeKind::ClassDirective(class) => {
                let name = bare(&attribute.value, at)?;
                Slot::Toggle {
                    node,
                    class: class.to_owned(),
                    name,
                }
            }
            AttributeKind::StyleBinding(property) => {
                let name = bare(&attribute.value, at)?;
                Slot::Bound {
                    node,
                    property: property.to_owned(),
                    name,
                }
            }
            AttributeKind::Listener(_) => return Err(refuse("listener", at)),
            AttributeKind::BindThis => return Err(refuse("bind:this", at)),
            AttributeKind::Binding(_) => return Err(refuse("binding", at)),
            AttributeKind::Scope | AttributeKind::Literal(_) | AttributeKind::Expression(_) => {
                return Err(refuse("attribute", at));
            }
        };
        self.slots.push(slot);
        Ok(())
    }

    fn child(&mut self, child: &Node) -> Result<(), Refusal> {
        match child {
            Node::Element(element) => self.element(element),
            Node::Text(text) => text
                .parts
                .iter()
                .try_for_each(|part| self.part(part, text.offset)),
            Node::Component(tag) => Err(refuse("component", tag.offset)),
            other => Err(refuse("block", offset_of(other))),
        }
    }

    /// A text part is a node of its own, as codegen creates one per part.
    fn part(&mut self, part: &Part, offset: usize) -> Result<(), Refusal> {
        let node = self.take();
        if let Part::Expr(expr) = part {
            let name = identifier(&expr.code).ok_or_else(|| refuse("expression", offset))?;
            self.slots.push(Slot::Text { node, name });
        }
        Ok(())
    }

    fn take(&mut self) -> usize {
        self.next += 1;
        self.next - 1
    }
}

/// The bare name `value` holds, or the refusal.
fn bare(value: &AttrValue, offset: usize) -> Result<String, Refusal> {
    value
        .expr_code()
        .and_then(identifier)
        .ok_or_else(|| refuse("expression", offset))
}

/// `code` when it is one identifier, spaces around it allowed.
fn identifier(code: &str) -> Option<String> {
    let code = code.trim();
    let mut chars = code.chars();
    let first = chars.next()?;
    let plain =
        (first.is_alphabetic() || first == '_') && chars.all(|c| c.is_alphanumeric() || c == '_');
    plain.then(|| code.to_owned())
}

fn offset_of(node: &Node) -> usize {
    match node {
        Node::Element(element) => element.offset,
        Node::Component(tag) => tag.offset,
        Node::Text(text) => text.offset,
        Node::If(block) => block.offset,
        Node::For(block) => block.offset,
        Node::Snippet(snippet) => snippet.offset,
        Node::Render(render) => render.offset,
    }
}

fn refuse(reason: &'static str, offset: usize) -> Refusal {
    Refusal { reason, offset }
}

#[cfg(test)]
#[path = "instance_judge_tests.rs"]
mod tests;
