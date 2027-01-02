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

use std::collections::BTreeMap;

use super::instance_judge::{Judged, judge, judge_element};
use crate::ast::{Document, Element, Node};

/// The subtrees with a template of their own, by their root element's
/// byte offset.
pub(crate) type Subtrees = BTreeMap<usize, Judged>;

/// The subtrees of `template` with a template of their own; none when
/// the whole template is instanceable. `reactive` says which script
/// names change after mount.
pub(crate) fn subtrees(template: &Document, reactive: &dyn Fn(&str) -> bool) -> Subtrees {
    let mut found = Subtrees::new();
    if whole(template, reactive).is_some() {
        return found;
    }
    for node in &template.children {
        walk(node, reactive, &mut found);
    }
    found
}

/// The one template the whole of `template` compiles to, if it does
/// (`instance_emit.rs` `instance_code`).
pub(crate) fn whole(template: &Document, reactive: &dyn Fn(&str) -> bool) -> Option<Judged> {
    judge(template)
        .ok()
        .filter(|judged| !judged.reads_any(reactive))
}

fn walk(node: &Node, reactive: &dyn Fn(&str) -> bool, found: &mut Subtrees) {
    let Node::Element(element) = node else {
        return;
    };
    if let Some(judged) = own_template(element, reactive) {
        found.insert(element.offset, judged);
        return;
    }
    for child in &element.children {
        walk(child, reactive, found);
    }
}

/// `element`'s template when it holds an element, the judge admits its
/// subtree and no value names a signal.
fn own_template(element: &Element, reactive: &dyn Fn(&str) -> bool) -> Option<Judged> {
    let holds_element = (element.children.iter()).any(|node| matches!(node, Node::Element(_)));
    if !holds_element {
        return None;
    }
    judge_element(element)
        .ok()
        .filter(|judged| !judged.reads_any(reactive))
}

#[cfg(test)]
#[path = "instance_subtrees_tests.rs"]
mod tests;
