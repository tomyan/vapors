//! A node-free instance's root in the nested evaluator (E712): answers
//! that need no nested tree (its leaf size, or its kept run asked the
//! same again), and its members named by template element and reserved
//! id in its record. The proof mode's ask counts live here too.

use std::rc::Rc;

use taffy::{LayoutInput, LayoutOutput, RunMode};
use vapors_dom::NodeId;

use super::super::Member;
use super::super::content::RegionContent;
use super::NestedBoxes;
use crate::dom_keyed::instance::Instance;
use crate::layout::boxes::Source;
use crate::layout::boxes::instance::{element_indices, node_free, out_of_flow_only, used_of};

/// A node-free root's instance and its template elements in tree order,
/// the order its element boxes are recorded in.
pub(super) type TemplateWalk<'a> = (&'a Instance, std::vec::IntoIter<u16>);

/// `root`'s walk when it is a node-free root.
pub(super) fn template_walk<'a>(source: &Source<'a>, root: NodeId) -> Option<TemplateWalk<'a>> {
    node_free(source, root).map(|instance| (instance, element_indices(instance).into_iter()))
}

/// Names `member`, the next element box of `root`'s record, as its
/// template element: its style from the instance, and its node as its
/// reserved id (E712 R3), so hits, cursors and the member's place answer
/// for it, not for the root.
pub(super) fn name_member(
    root: NodeId,
    member: &mut Member,
    (instance, indices): &mut TemplateWalk<'_>,
    content: &mut RegionContent,
) {
    let index = indices
        .next()
        .expect("a template element for each element box");
    let used = Rc::clone(used_of(instance, index));
    member.takes_pointer = used.takes_pointer;
    member.visible = used.visible;
    member.template = Some(index);
    member.node = instance.id_of(root, usize::from(index));
    content.template_styles.push(used);
}

impl NestedBoxes<'_> {
    /// An answer for a node-free root with no nested tree: its leaf size,
    /// or its last run asked the same again (E712 proof mode; other
    /// regions are asked in full).
    pub(super) fn node_free_answer(
        &self,
        root: NodeId,
        inputs: &LayoutInput,
    ) -> Option<LayoutOutput> {
        if let Some(output) = self.node_free_size(root, inputs) {
            return Some(output);
        }
        let (asked, output) = self.node_free_runs.get(&root)?;
        same_run(asked, inputs).then(|| output.clone())
    }

    /// A node-free root asked only its size, when its style and the ask
    /// decide it: Taffy's leaf answer (`compute_leaf_layout`), which asks
    /// for no content then. Any ask that needs the content, or resolves a
    /// calc, goes to the nested tree.
    fn node_free_size(&self, root: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        if inputs.run_mode != RunMode::ComputeSize {
            return None;
        }
        let instance = node_free(self.source, root)?;
        let empty = out_of_flow_only(instance);
        let style = &self.source.used.get(&root)?.layout;
        let (content, calc) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
        let output = taffy::compute_leaf_layout(
            *inputs,
            &**style,
            |_, _| {
                calc.set(true);
                0.0
            },
            // a root of no in-flow content has none to measure
            |_, _| {
                content.set(!empty);
                taffy::Size::ZERO
            },
        );
        (!content.get() && !calc.get()).then_some(output)
    }
}

/// Whether a node-free root's run under `asked` answers `inputs` too:
/// the same inputs but perhaps the parent's height, with both sides of
/// the root known. Its size is then the known size, its padding and
/// border resolve against the parent's width, and its members are laid
/// out against its own size, so the parent's height reaches nothing in
/// the run. (On a node-built row the root runs again and its children
/// answer from their caches, whose keys hold the row's size.)
fn same_run(asked: &LayoutInput, inputs: &LayoutInput) -> bool {
    let known = inputs.known_dimensions;
    let parent_width = |input: &LayoutInput| input.parent_size.width;
    let rest = |input: &LayoutInput| LayoutInput {
        parent_size: taffy::Size::NONE,
        ..*input
    };
    known.width.is_some()
        && known.height.is_some()
        && parent_width(asked) == parent_width(inputs)
        && rest(asked) == rest(inputs)
}

#[cfg(feature = "e712-node-free")]
thread_local! {
    /// Each kind of ask the evaluator met, counted (E712 proof mode's
    /// diagnosis; taken by `Document::e712_asks_taken`).
    pub(crate) static ASKS: std::cell::RefCell<std::collections::BTreeMap<String, usize>> =
        std::cell::RefCell::default();
    /// The layout passes since the asks were last taken.
    pub(crate) static PASS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "e712-node-free")]
pub(super) fn note_ask(inputs: &LayoutInput) {
    let kind = |space: taffy::AvailableSpace| match space {
        taffy::AvailableSpace::Definite(_) => "definite",
        taffy::AvailableSpace::MinContent => "min",
        taffy::AvailableSpace::MaxContent => "max",
    };
    let pass = PASS.with(std::cell::Cell::get);
    let ask = format!(
        "pass {pass} {:?} {:?} known {:?} avail w {} h {} parent {:?} axis {:?}",
        inputs.run_mode,
        inputs.sizing_mode,
        inputs.known_dimensions,
        kind(inputs.available_space.width),
        kind(inputs.available_space.height),
        inputs.parent_size,
        inputs.axis,
    );
    ASKS.with(|asks| *asks.borrow_mut().entry(ask).or_default() += 1);
}
