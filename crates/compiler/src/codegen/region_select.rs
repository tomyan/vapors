//! The template elements marked as region roots (E559 P2, private):
//! the largest elements with child elements whose whole template
//! subtree is elements and text, with every descendant element judged
//! eligible as a member (`region_judge.rs`). The rule is general: it
//! reads tags, the template's shape and the styles analysis, never a
//! template's name. The run-time guard verifies each mark and falls
//! back to ordinary boxes when it refuses.

use std::collections::BTreeSet;

use super::key_winners::Winners;
use super::region_judge::Judged;
use crate::ast::{Element, Node};
use crate::source::Source;

/// The marked elements, by position, and why the others were not.
#[derive(Debug, Default)]
pub(crate) struct RegionMarks {
    pub(crate) at: BTreeSet<(usize, usize)>,
    pub(crate) counts: MarkCounts,
}

/// Elements with child elements, outermost of each reason only.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct MarkCounts {
    pub(crate) marked: usize,
    /// Every member eligible but for guard longhands decided at run time.
    pub(crate) lost_to_variable: usize,
    /// A member the analysis cannot judge.
    pub(crate) unjudgeable: usize,
    /// A member the guard refuses, or a block, component or snippet.
    pub(crate) refused: usize,
    /// The longhand (or `tag`, `block`) each outermost loss names first.
    pub(crate) reasons: BTreeSet<&'static str>,
}

/// Why one element is no root, outermost first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lost {
    Variable(&'static str),
    Unjudgeable,
    Refused(&'static str),
}

/// The marks of `template`, judged by `winners`.
pub(crate) fn marks(template: &[Node], winners: &Winners<'_>, source: &Source) -> RegionMarks {
    let mut found = RegionMarks::default();
    let mut walk = Walk {
        winners,
        source,
        found: &mut found,
    };
    walk.nodes(template, None);
    found
}

struct Walk<'a, 'b> {
    winners: &'a Winners<'a>,
    source: &'a Source,
    found: &'b mut RegionMarks,
}

impl Walk<'_, '_> {
    /// Walks `nodes`, under an element lost for `above` (counted there).
    fn nodes(&mut self, nodes: &[Node], above: Option<Lost>) {
        for node in nodes {
            match node {
                Node::Element(element) => self.element(element, above),
                Node::If(_) | Node::For(_) | Node::Snippet(_) | Node::Component(_) => {
                    self.blocks(node, above);
                }
                Node::Text(_) | Node::Render(_) => {}
            }
        }
    }

    fn element(&mut self, element: &Element, above: Option<Lost>) {
        let parent = element
            .children
            .iter()
            .any(|n| matches!(n, Node::Element(_)));
        if !parent {
            return;
        }
        let position = self.source.position(element.offset);
        let root = lost(self.winners.region_root(position));
        let items = leaves(&element.children);
        match worse(root, self.members(&element.children, position, items)) {
            None => {
                self.found.at.insert(position);
                self.found.counts.marked += 1;
            }
            Some(lost) => {
                self.count(lost, above);
                self.nodes(&element.children, Some(lost));
            }
        }
    }

    /// The children of a block, component tag or snippet: walked, never members.
    fn blocks(&mut self, node: &Node, above: Option<Lost>) {
        for children in block_children(node) {
            self.nodes(children, above);
        }
    }

    fn count(&mut self, lost: Lost, above: Option<Lost>) {
        if above.is_some() && rank(above) == rank(Some(lost)) {
            return;
        }
        let counts = &mut self.found.counts;
        let (count, reason) = match lost {
            Lost::Variable(name) => (&mut counts.lost_to_variable, name),
            Lost::Unjudgeable => (&mut counts.unjudgeable, "unjudgeable"),
            Lost::Refused(name) => (&mut counts.refused, name),
        };
        *count += 1;
        counts.reasons.insert(reason);
    }

    /// Why `nodes` cannot all be members, worst first; `None` when they
    /// can. `items`: they are the candidate root's children and every
    /// one is a leaf, so the root may be a row of items.
    fn members(&self, nodes: &[Node], parent: (usize, usize), items: bool) -> Option<Lost> {
        let mut worst = None;
        for node in nodes {
            let lost = match node {
                Node::Text(_) => None,
                Node::Element(element) => self.member(element, parent, items),
                _ => Some(Lost::Refused("block")),
            };
            worst = worse(worst, lost);
        }
        worst
    }

    fn member(&self, element: &Element, parent: (usize, usize), item: bool) -> Option<Lost> {
        let position = self.source.position(element.offset);
        let judged = self
            .winners
            .region_member((position, &element.tag), parent, item);
        worse(
            lost(judged),
            self.members(&element.children, position, false),
        )
    }
}

/// Whether every element among `nodes` holds no element, and no block
/// is among them: what a row of the row program's items is made of.
fn leaves(nodes: &[Node]) -> bool {
    nodes.iter().all(|node| match node {
        Node::Text(_) => true,
        Node::Element(element) => element.children.iter().all(|n| matches!(n, Node::Text(_))),
        _ => false,
    })
}

/// Why a judgement makes no mark; `None` when eligible.
fn lost(judged: Judged) -> Option<Lost> {
    match judged {
        Judged::Eligible => None,
        Judged::Variable(name) => Some(Lost::Variable(name)),
        Judged::Unjudgeable => Some(Lost::Unjudgeable),
        Judged::Refused(name) => Some(Lost::Refused(name)),
    }
}

/// Refused over unjudgeable over variable over none.
fn worse(a: Option<Lost>, b: Option<Lost>) -> Option<Lost> {
    if rank(b) > rank(a) { b } else { a }
}

fn rank(lost: Option<Lost>) -> u8 {
    match lost {
        None => 0,
        Some(Lost::Variable(_)) => 1,
        Some(Lost::Unjudgeable) => 2,
        Some(Lost::Refused(_)) => 3,
    }
}

/// The node lists under a block, component tag or snippet.
fn block_children(node: &Node) -> Vec<&[Node]> {
    match node {
        Node::If(block) => [Some(&block.then[..]), block.otherwise.as_deref()]
            .into_iter()
            .flatten()
            .collect(),
        Node::For(block) => vec![&block.children[..]],
        Node::Snippet(snippet) => vec![&snippet.children[..]],
        Node::Component(tag) => vec![&tag.children[..]],
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "region_select_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "region_select_bench_tests.rs"]
mod bench_tests;

#[cfg(test)]
#[path = "region_centred_tests.rs"]
mod centred_tests;
#[cfg(test)]
#[path = "region_pill_tests.rs"]
mod pill_tests;

#[cfg(test)]
#[path = "region_unmatched_tests.rs"]
mod unmatched_tests;
