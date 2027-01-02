//! The rules of a component's own sheet that would make a compact
//! subtree ordinary at its first restyle, so that selecting it would
//! cost more than building it node by node. The runtime refuses a
//! template element that a rule testing `:hover` or `:active` could
//! reach once those tests are removed, and one a `:has()` could find
//! (`vapors-elements` `style/instance_risks.rs`); a template element
//! takes no state. This is the same test made before any element
//! exists: a rule is a risk when it tests either state or holds
//! `:has()`, and it reaches a subtree when its subject could be one of
//! the subtree's elements by tag and class (`class` and `class:`
//! toggles). It errs towards reaching: a subtree it keeps node by node
//! builds as with instances off, while one it misses is still refused
//! at run time, as before.

use vapors_css::selector::{Compound, PseudoClass, Selector, state_flags};
use vapors_css::tree::States;

use super::attribute_kind::{AttributeKind, kind};
use crate::ast::{Element, Node, Section};

/// The subjects of the component sheet's risky rules.
pub(crate) struct Risks {
    subjects: Vec<Compound>,
    /// The sheet did not parse: every subtree is kept node by node
    /// (the style check refuses the component anyway).
    unreadable: bool,
}

/// The risks of `style`, the component's `<style>`; none without one.
pub(crate) fn risks(style: Option<&Section>) -> Risks {
    let Some(style) = style else {
        return Risks {
            subjects: Vec::new(),
            unreadable: false,
        };
    };
    let Ok(sheet) = vapors_css::parse(&style.text) else {
        return Risks {
            subjects: Vec::new(),
            unreadable: true,
        };
    };
    let risky = sheet
        .rules
        .iter()
        .map(|rule| &rule.selector)
        .filter(|s| risky(s));
    let subjects = risky.filter_map(|selector| selector.compounds.last().cloned());
    Risks {
        subjects: subjects.collect(),
        unreadable: false,
    }
}

impl Risks {
    /// Whether a risky rule's subject could be `element` or an element
    /// under it.
    pub(crate) fn reach(&self, element: &Element) -> bool {
        self.unreadable
            || self
                .subjects
                .iter()
                .any(|subject| may_match(subject, element))
            || (element.children.iter())
                .any(|node| matches!(node, Node::Element(child) if self.reach(child)))
    }
}

/// Whether `selector` tests hover or active anywhere, or holds `:has()`.
fn risky(selector: &Selector) -> bool {
    let states = state_flags(selector);
    let pointer = States::HOVER.union(States::ACTIVE);
    states.without(pointer) != states || holds_has(selector)
}

fn holds_has(selector: &Selector) -> bool {
    let nested = |pseudo: &PseudoClass| match pseudo {
        PseudoClass::Has(_) => true,
        PseudoClass::Not(list)
        | PseudoClass::Is(list)
        | PseudoClass::Where(list)
        | PseudoClass::Global(list) => list.iter().any(holds_has),
        _ => false,
    };
    (selector.compounds.iter()).any(|compound| compound.pseudo_classes.iter().any(nested))
}

/// Whether `subject` could match `element`: its tag, and every class it
/// names among the element's literal classes and toggles. An element
/// whose `class` is not a literal could hold any class.
fn may_match(subject: &Compound, element: &Element) -> bool {
    let tag = (subject.tag.as_deref())
        .is_none_or(|tag| tag == "*" || tag.eq_ignore_ascii_case(&element.tag));
    let Some(classes) = classes(element) else {
        return tag;
    };
    tag && subject.classes.iter().all(|class| classes.contains(class))
}

/// `element`'s literal classes and toggled ones; `None` when its
/// `class` is not a literal.
fn classes(element: &Element) -> Option<Vec<String>> {
    let mut classes = Vec::new();
    for attribute in element.attributes.iter() {
        match kind(attribute) {
            AttributeKind::Class => {
                let literal = attribute.value.literal()?;
                classes.extend(literal.split_whitespace().map(str::to_owned));
            }
            AttributeKind::ClassDirective(class) => classes.push(class.to_owned()),
            _ => {}
        }
    }
    Some(classes)
}

#[cfg(test)]
#[path = "instance_subtree_style_tests.rs"]
mod tests;
