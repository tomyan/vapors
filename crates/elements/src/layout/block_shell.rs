//! A block container whose children are all absolutely positioned, laid
//! out once per shell in a layout (entry 321, L3). A list's order row is
//! such a container: Taffy's block pass (taffy 0.15.1 `compute/block.rs`,
//! `compute_block_layout` 374-474, `compute_inner` 478-850) lays none of
//! its children out. It answers from the container's style, its
//! `LayoutInput`, whether it is the root of its block formatting context,
//! and each child's style (`generate_item_list` 876-970), and emits one
//! out-of-flow candidate per child, in order. Rows whose shells are equal
//! therefore get one answer, but for the candidates' nodes, so the first
//! row's answer is kept and a later row takes a copy with its own
//! children named.
//!
//! What the key holds, and why it is all the pass reads:
//! - the container's style and each child's (`shared_style::same`); a
//!   `calc()` is held by its address, so it resolves alike only where the
//!   style that holds it is shared. Styles compare by value, where
//!   `-0.0` equals `0.0`, so two styles that differ only in a zero's
//!   sign match and share one answer (two inputs that differ so do
//!   not). Where the pass divides by the value, the answers differ:
//!   the container's `aspect-ratio: 0` and `-0` (the parser takes both)
//!   give a known width's height as `+inf` and `-inf`, so a container
//!   with a zero ratio is not kept (`is_shell`). A child's ratio does
//!   not change the answer: the pass sizes every item by it, but reads
//!   that size for in-flow items only (taffy 0.15.1 `compute/block.rs`
//!   1037, 1151, 1388-1424);
//! - the input, every float compared by its bits;
//! - the block context as the pass reads it, with floats off (taffy's
//!   `float_layout` is off): none, or whether it is its formatting
//!   context's root (`is_bfc_root`, read at 580).
//!
//! A child with `display: none` gets a hidden layout from the pass
//! (845-862), a side effect a copy would skip, so such a container is not
//! kept; nor is one with an in-flow child, which the pass lays out. The
//! out-of-flow pass (`tree_oof.rs`, or Taffy's) runs after either answer.
//! Shells are forgotten when the layout ends. The debug build's fresh
//! layout (`lanes_enabled` off) never reaches this, so it compares a copy
//! with Taffy's pass.

use std::rc::Rc;

use taffy::{
    AvailableSpace, BlockContext, Display, LayoutInput, LayoutOutput, NodeId, Position, Size,
    Style, compute_block_layout,
};

use super::shared_style::same;
use super::tree::BoxTree;

/// The most shells one layout keeps: a lookup compares the container
/// with each, so the bound is on what a container that matches none
/// costs. The bench's orders list has one.
const MOST_SHELLS: usize = 8;

/// The shells kept this layout, first seen first.
#[derive(Default)]
pub(crate) struct Shells(Vec<Shell>);

/// One container's key and the answer Taffy's block pass gave it.
struct Shell {
    container: Rc<Style>,
    children: Vec<Rc<Style>>,
    input: LayoutInput,
    context: Option<bool>,
    output: LayoutOutput,
}

impl BoxTree<'_> {
    /// The block container at `id` laid out by Taffy's block pass, or
    /// its answer copied from an equal shell laid out before it in this
    /// layout.
    pub(super) fn block_or_shell(
        &mut self,
        id: NodeId,
        inputs: LayoutInput,
        block: Option<&mut BlockContext<'_>>,
    ) -> LayoutOutput {
        let slot = usize::from(id);
        if !self.is_shell(slot) {
            return compute_block_layout(self, id, inputs, block);
        }
        let context = block.as_ref().map(|context| context.is_bfc_root());
        if let Some(output) = self.shell_answer(slot, &inputs, context) {
            self.lane_counts.shells_answered += 1;
            return output;
        }
        let output = compute_block_layout(self, id, inputs, block);
        self.keep_shell(slot, inputs, context, &output);
        output
    }

    /// Whether the container in `slot` has children, every one of them
    /// absolutely positioned and generating a box, and no zero aspect
    /// ratio of either sign (`-0.0 == 0.0`), which the pass divides by.
    fn is_shell(&self, slot: usize) -> bool {
        let node = &self.boxes[slot];
        let children = &node.children;
        node.style.aspect_ratio != Some(0.0)
            && !children.is_empty()
            && children.iter().all(|&child| {
                let style = &self.boxes[child].style;
                style.position == Position::Absolute && style.display != Display::None
            })
    }

    fn shell_answer(
        &self,
        slot: usize,
        inputs: &LayoutInput,
        context: Option<bool>,
    ) -> Option<LayoutOutput> {
        let node = &self.boxes[slot];
        let shell = self.shells.0.iter().find(|shell| {
            shell.context == context
                && same_input(&shell.input, inputs)
                && same(&shell.container, &node.style)
                && shell.children.len() == node.children.len()
                && (shell.children.iter().zip(&node.children))
                    .all(|(theirs, &child)| same(theirs, &self.boxes[child].style))
        })?;
        let mut output = shell.output.clone();
        name_children(&mut output, &node.children);
        Some(output)
    }

    fn keep_shell(
        &mut self,
        slot: usize,
        input: LayoutInput,
        context: Option<bool>,
        output: &LayoutOutput,
    ) {
        if self.shells.0.len() >= MOST_SHELLS {
            return;
        }
        let node = &self.boxes[slot];
        let children = node.children.iter();
        self.shells.0.push(Shell {
            container: Rc::clone(&node.style),
            children: children
                .map(|&child| Rc::clone(&self.boxes[child].style))
                .collect(),
            input,
            context,
            output: output.clone(),
        });
    }
}

/// The copied answer's candidates renamed to `children`: the pass emits
/// one per child, in order, when every child is absolutely positioned,
/// and none to a size query (`compute_inner` 778).
fn name_children(output: &mut LayoutOutput, children: &[usize]) {
    let candidates = output.oof_candidates.as_mut_slice();
    assert!(
        candidates.is_empty() || candidates.len() == children.len(),
        "a block shell's answer names {} out-of-flow boxes for {} absolute children",
        candidates.len(),
        children.len()
    );
    for (candidate, &child) in candidates.iter_mut().zip(children) {
        candidate.node = NodeId::from(child);
    }
}

/// Whether two inputs are equal, every float compared by its bits: a
/// `-0.0` asked where `0.0` was is another input here.
fn same_input(a: &LayoutInput, b: &LayoutInput) -> bool {
    a == b
        && bits(a.known_dimensions) == bits(b.known_dimensions)
        && bits(a.parent_size) == bits(b.parent_size)
        && space_bits(a.available_space) == space_bits(b.available_space)
}

fn bits(size: Size<Option<f32>>) -> [Option<u32>; 2] {
    [size.width.map(f32::to_bits), size.height.map(f32::to_bits)]
}

fn space_bits(size: Size<AvailableSpace>) -> [Option<u32>; 2] {
    let definite = |space: AvailableSpace| match space {
        AvailableSpace::Definite(value) => Some(value.to_bits()),
        AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
    };
    [definite(size.width), definite(size.height)]
}

#[cfg(test)]
#[path = "block_shell_tests.rs"]
mod tests;
