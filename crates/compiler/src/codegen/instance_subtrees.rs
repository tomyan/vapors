//! The subtrees of a component that is not instanceable as a whole
//! which each compile to a template of their own (mixed compact
//! regions): the largest elements outside any block whose whole
//! subtree the judge admits (`instance_judge.rs`), holding at least one
//! element, with no value naming a signal. Each element the judge
//! refuses (a listener, a binding, a block, a component, a signal's
//! hole, a tag with behaviour of its own) stays node by node, as does
//! the path from the component's root to it; its siblings that qualify
//! mount compact. An element inside a block or a component's children
//! is never one: names bound there (a loop's item, a snippet's
//! parameter) are not the script's, which the judge's bare names are.
//! Nor is an element holding a list of as many children as a lane
//! frames (`crowded`): its rows take templates of their own instead.
//! Nor is one that a rule of the component's sheet testing `:hover`,
//! `:active` or `:has()` could reach (`instance_subtree_style.rs`): the
//! runtime would make it ordinary at its first restyle, which costs
//! more than building it node by node.

use std::collections::BTreeMap;

use super::instance_judge::{Judged, judge, judge_element};
use super::instance_subtree_style::Risks;
use crate::ast::{Document, Element, Node};

/// The subtrees with a template of their own, by their root element's
/// byte offset.
pub(crate) type Subtrees = BTreeMap<usize, Judged>;

/// The subtrees of `template` with a template of their own; none when
/// the whole template is instanceable. `reactive` says which script
/// names change after mount.
pub(crate) fn subtrees(
    template: &Document,
    reactive: &dyn Fn(&str) -> bool,
    risks: &Risks,
) -> Subtrees {
    let mut found = Subtrees::new();
    if whole(template, reactive).is_some() {
        return found;
    }
    let select = Select { reactive, risks };
    for node in &template.children {
        select.walk(node, &mut found);
    }
    found
}

/// What selection reads besides the template.
struct Select<'a> {
    reactive: &'a dyn Fn(&str) -> bool,
    risks: &'a Risks,
}

/// The one template the whole of `template` compiles to, if it does
/// (`instance_emit.rs` `instance_code`).
pub(crate) fn whole(template: &Document, reactive: &dyn Fn(&str) -> bool) -> Option<Judged> {
    judge(template)
        .ok()
        .filter(|judged| !judged.reads_any(reactive))
}

impl Select<'_> {
    fn walk(&self, node: &Node, found: &mut Subtrees) {
        let Node::Element(element) = node else {
            return;
        };
        if let Some(judged) = self.own_template(element) {
            found.insert(element.offset, judged);
            return;
        }
        for child in &element.children {
            self.walk(child, found);
        }
    }

    /// `element`'s template when it holds an element, is not crowded,
    /// the judge admits its subtree, no value names a signal and no
    /// risky rule of the sheet reaches it (`instance_subtree_style.rs`).
    fn own_template(&self, element: &Element) -> Option<Judged> {
        let holds_element = (element.children.iter()).any(|node| matches!(node, Node::Element(_)));
        if !holds_element || crowded(element) || self.risks.reach(element) {
            return None;
        }
        judge_element(element)
            .ok()
            .filter(|judged| !judged.reads_any(self.reactive))
    }
}

/// Whether `element` or an element under it has as many children as a
/// lane frames (`vapors_dom::instance::FRAMED_CHILDREN`). The region
/// that a template's root lays out as refuses such a box, because
/// framing its children needs boxes of their own, so a list of that
/// many rows keeps its lane only if the list stays node by node and
/// each row takes a template of its own (`walk` goes on to them). Text
/// children count: each may be a box.
fn crowded(element: &Element) -> bool {
    let boxes =
        (element.children.iter()).filter(|node| matches!(node, Node::Element(_) | Node::Text(_)));
    boxes.count() >= vapors_dom::instance::FRAMED_CHILDREN
        || (element.children.iter())
            .any(|node| matches!(node, Node::Element(child) if crowded(child)))
}

#[cfg(test)]
#[path = "instance_subtrees_tests.rs"]
mod tests;
