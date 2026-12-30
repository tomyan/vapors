//! The tree checks' answers kept per template (entry 307 prototype). A
//! keyed element's tree checks (`check::check_node` and
//! `check::style_attribute_refusal`) read only its own data and the
//! declared events, so elements of one `StyleKey` with equal inputs
//! get one answer. Each key keeps the inputs it was last answered for
//! and its style texts' answers; an element whose inputs match reuses
//! the answer, any other is checked fresh. Only whether a check refuses
//! is kept: the refusals themselves come from a walk over the tree
//! (`style_checks::walked`), so their text and order are unchanged.
//! Debug builds also check fresh on every reuse and panic when the two
//! differ, naming the template and the element.

use std::collections::{BTreeSet, HashMap};

use rustc_hash::FxHashMap;

use vapors_dom::{NodeId, StyleKey};

use crate::arena::Arena;
use crate::attributes::Attributes;
use crate::check::{check_node, describe, style_attribute_refusal};
use crate::node::Element;

/// The style texts kept per key; a key's texts past it are checked
/// fresh. The bench's order rows bind about a hundred fill widths to
/// one key (an estimate from `order_parts.rs`'s progress values).
const STYLE_TEXTS_PER_KEY: usize = 256;

/// The answers kept per `StyleKey`, and how often each was reused.
#[derive(Default)]
pub(crate) struct CheckAnswers {
    /// By the key's address; looked up twice for every element checked.
    keys: FxHashMap<usize, KeyAnswers>,
    /// Tree checks run fresh, reused; style checks run fresh, reused.
    counts: [usize; 4],
}

#[derive(Default)]
struct KeyAnswers {
    tree: Option<TreeAnswer>,
    /// The style check's answer for an element without a `style` text.
    unstyled: Option<bool>,
    /// The style check's answers by `style` text.
    styled: HashMap<String, bool>,
}

impl KeyAnswers {
    /// The style check's kept answer for `text`, looked up without
    /// copying it.
    fn style(&self, text: Option<&str>) -> Option<bool> {
        match text {
            None => self.unstyled,
            Some(text) => self.styled.get(text).copied(),
        }
    }

    /// Keeps the style check's answer for `text`, unless the key keeps
    /// `STYLE_TEXTS_PER_KEY` texts already.
    fn keep_style(&mut self, text: Option<&str>, refuses: bool) {
        match text {
            None => self.unstyled = Some(refuses),
            Some(text) if self.styled.len() < STYLE_TEXTS_PER_KEY => {
                self.styled.insert(text.to_owned(), refuses);
            }
            Some(_) => {}
        }
    }
}

/// What `check_node` reads of a keyed element, and its answer. The
/// declared events are kept by count: `Dom::declare_events` only adds.
struct TreeAnswer {
    declared: usize,
    tag: String,
    /// Every attribute but `style`, which `check_node` does not read.
    attributes: Attributes,
    refused: Vec<String>,
    events: Vec<String>,
    refuses: bool,
}

impl TreeAnswer {
    fn of(element: &Element, declared: usize, refuses: bool) -> Self {
        Self {
            declared,
            tag: element.tag.to_string(),
            attributes: element.attributes.without("style"),
            refused: element.refused.clone(),
            events: element.listeners.iter().map(|(e, _)| e.clone()).collect(),
            refuses,
        }
    }

    fn matches(&self, element: &Element, declared: usize) -> bool {
        self.declared == declared
            && self.tag == element.tag
            && self.refused == element.refused
            && self
                .events
                .iter()
                .eq(element.listeners.iter().map(|(e, _)| e))
            && (self.attributes).matches_without(&element.attributes, "style")
    }
}

/// `node`'s key and element, when a keyed element of its key's tag.
fn keyed(arena: &Arena, node: NodeId) -> Option<(&'static StyleKey, &Element)> {
    let element = arena.get(node, "check_answers").element()?;
    let key = element.key.filter(|key| key.tag == element.tag)?;
    Some((key, element))
}

fn address(key: &'static StyleKey) -> usize {
    std::ptr::from_ref(key) as usize
}

impl CheckAnswers {
    /// Whether `check_node` refuses `node`. An input element is checked
    /// fresh: its check reads its properties too.
    pub(crate) fn tree_refuses(
        &mut self,
        arena: &Arena,
        node: NodeId,
        declared: &BTreeSet<String>,
    ) -> bool {
        let fresh = || !check_node(arena, node, declared).is_empty();
        // a compact root's answer holds its members' refusals, which the
        // cache does not compare (N1 §3.1, R5-1): asked afresh
        let cached = |e: &&Element| {
            e.tag != "input" && !e.instance.as_ref().is_some_and(|i| i.is_node_free())
        };
        let Some((key, element)) = keyed(arena, node).filter(|(_, e)| cached(e)) else {
            return fresh();
        };
        let entry = self.keys.entry(address(key)).or_default();
        if let Some(answer) = entry
            .tree
            .as_ref()
            .filter(|a| a.matches(element, declared.len()))
        {
            self.counts[1] += 1;
            verify(answer.refuses, fresh, "tree", key, || describe(arena, node));
            return answer.refuses;
        }
        self.counts[0] += 1;
        let refuses = fresh();
        entry.tree = Some(TreeAnswer::of(element, declared.len(), refuses));
        refuses
    }

    /// Whether `style_attribute_refusal` refuses `node`. An svg element
    /// is checked fresh: its presentation attributes are read too.
    pub(crate) fn style_refuses(&mut self, arena: &Arena, node: NodeId) -> bool {
        let fresh = || style_attribute_refusal(arena, node).is_some();
        let Some((key, element)) = keyed(arena, node).filter(|(_, e)| !is_svg(e)) else {
            return fresh();
        };
        let text = element.attributes.get("style");
        let entry = self.keys.entry(address(key)).or_default();
        if let Some(refuses) = entry.style(text) {
            self.counts[3] += 1;
            verify(refuses, fresh, "style attribute", key, || {
                describe(arena, node)
            });
            return refuses;
        }
        self.counts[2] += 1;
        let refuses = fresh();
        entry.keep_style(text, refuses);
        refuses
    }

    /// (tree checks run fresh, reused; style checks run fresh, reused).
    #[cfg(test)]
    pub(crate) fn counts(&self) -> (usize, usize, usize, usize) {
        let [a, b, c, d] = self.counts;
        (a, b, c, d)
    }

    #[cfg(test)]
    pub(crate) fn forge_tree_refuses(&mut self, key: &'static StyleKey, refuses: bool) {
        let kept = self
            .keys
            .get_mut(&address(key))
            .and_then(|k| k.tree.as_mut());
        kept.expect("an answer kept for the key").refuses = refuses;
    }
}

fn is_svg(element: &Element) -> bool {
    vapors_css::cascade::SVG_TAGS.contains(&&*element.tag)
}

/// In a debug build, panics when the kept answer differs from a fresh
/// check: an input the check reads is missing from the match above.
fn verify(
    kept: bool,
    fresh: impl FnOnce() -> bool,
    check: &str,
    key: &StyleKey,
    named: impl FnOnce() -> String,
) {
    if !cfg!(debug_assertions) {
        return;
    }
    let found = fresh();
    assert_eq!(
        kept,
        found,
        "the {check} check's answer kept for the template at {} differs from a fresh check of {}: kept {kept}, fresh {found}; an input the check reads is missing from check_answers.rs's match. Reproduce with the failing test",
        key.site,
        named()
    );
}

#[cfg(test)]
#[path = "check_answers_tests.rs"]
mod tests;
