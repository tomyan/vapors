//! An out-of-flow box asked again after its containing block changed
//! width, answered as it was asked before (docs/plans/
//! resize-keeps-styles.md, section 7). Taffy asks an absolute or fixed
//! box with its containing block's size and the width left of its
//! insets, and keys its cache on both, so every such box under a row
//! that follows the window misses on each width, and asks its children
//! with a new available width in turn. A box at a px `left` or `right`
//! that holds no percentage, and was narrower than the width it was
//! given, answers the same at any width still greater: its ask is
//! replaced by the earlier one it recorded (`LayoutBox::asked`), which
//! Taffy's cache answers.
//!
//! Three states: an ask the record shows equal is replaced; one it
//! shows nothing for, or a box the rule does not cover, is asked as
//! Taffy asked it. Never a guess: a box that filled or overflowed its
//! width may have wrapped or been clamped, and is asked again.
//!
//! RELAXED: the rule rests on two properties of Taffy 0.15.1 that its
//! source shows and nothing proves (section 7.3): a size query at a
//! definite width answers the same at every width above its answer,
//! and a layout with both dimensions known reads the available width
//! and the parent size only for the box's own percentages. The guards
//! are the debug check's fresh layout, which asks Taffy plainly
//! (`layout_check.rs`, `Settling::reuse` off) on every debug update,
//! and the Chromium corpus taken through its viewports
//! (`elements-corpus/tests/corpus_resized.rs`). A Taffy upgrade is the
//! time to read both properties again.

use taffy::{AvailableSpace, CompactLength, LayoutInput, NodeId, Position, RunMode, Style};

use super::asked::Asked;
use super::boxes::LayoutBox;
use super::tree::BoxTree;

impl BoxTree<'_> {
    /// `inputs`, or the earlier ask of the box at `id` that stands for
    /// them.
    pub(super) fn as_asked_before(&self, id: NodeId, inputs: LayoutInput) -> LayoutInput {
        if !self.reuse {
            return inputs;
        }
        let node = &self.boxes[usize::from(id)];
        if !fixes_one_edge(node) || !plain(&node.style) {
            return inputs;
        }
        let Some(earlier) = node.asked.iter().find(|asked| stands_for(asked, &inputs)) else {
            return inputs;
        };
        if self.below_are_plain(node) {
            earlier.input
        } else {
            inputs
        }
    }

    /// Whether no box below `node` holds a percentage or a calc.
    fn below_are_plain(&self, node: &LayoutBox) -> bool {
        node.children.iter().all(|&child| {
            let child = &self.boxes[child];
            plain(&child.style) && plain_insets(&child.style) && self.below_are_plain(child)
        })
    }
}

/// Whether `node` is an out-of-flow box placed from one horizontal
/// edge in px, with no size of its own to keep in proportion: its
/// width is then its content's, whatever its containing block's.
fn fixes_one_edge(node: &LayoutBox) -> bool {
    let style = &node.style;
    let out_of_flow = matches!(style.position, Position::Absolute | Position::Fixed);
    let px = |raw: CompactLength| raw.tag() == CompactLength::LENGTH_TAG;
    let (left, right) = (style.inset.left.into_raw(), style.inset.right.into_raw());
    let one_edge = px(left) && right.is_auto() || left.is_auto() && px(right);
    out_of_flow && one_edge && node.natural.is_none() && style.aspect_ratio.is_none()
}

fn relative(raw: CompactLength) -> bool {
    raw.tag() == CompactLength::PERCENT_TAG || raw.has_calc()
}

/// Whether `style`'s sizes, limits, margins, padding, borders, gaps
/// and flex basis hold no percentage and no calc, which may hold one.
fn plain(style: &Style) -> bool {
    let (size, min, max) = (style.size, style.min_size, style.max_size);
    let (margin, padding, border) = (style.margin, style.padding, style.border);
    let sizes = [size.width.into_raw(), size.height.into_raw()];
    let least = [min.width.into_raw(), min.height.into_raw()];
    let most = [max.width.into_raw(), max.height.into_raw()];
    let own = [
        style.flex_basis.into_raw(),
        style.gap.width.into_raw(),
        style.gap.height.into_raw(),
    ];
    let margins = [margin.left, margin.right, margin.top, margin.bottom]
        .map(taffy::LengthPercentageAuto::into_raw);
    let insides = [padding.left, padding.right, padding.top, padding.bottom];
    let borders = [border.left, border.right, border.top, border.bottom];
    let edges = insides
        .into_iter()
        .chain(borders)
        .map(taffy::LengthPercentage::into_raw);
    let all = sizes.into_iter().chain(least).chain(most).chain(own);
    !all.chain(margins).chain(edges).any(relative)
}

/// Whether `style`'s insets hold no percentage and no calc.
fn plain_insets(style: &Style) -> bool {
    let inset = style.inset;
    let sides = [inset.left, inset.right, inset.top, inset.bottom];
    !sides.into_iter().any(|v| relative(v.into_raw()))
}

/// Whether `earlier` stands for `inputs`: the same ask but for the
/// available width and the parent width, both available widths
/// definite, and evidence that the box answers the same. A layout is
/// asked with both dimensions known and reads neither width. A size
/// query needs the widths equal, or the box's answer narrower than
/// both: it was at its max-content width, and is at any greater.
fn stands_for(earlier: &Asked, inputs: &LayoutInput) -> bool {
    let (AvailableSpace::Definite(was), AvailableSpace::Definite(now)) = (
        earlier.input.available_space.width,
        inputs.available_space.width,
    ) else {
        return false;
    };
    let mut same = earlier.input;
    same.available_space.width = inputs.available_space.width;
    same.parent_size.width = inputs.parent_size.width;
    if earlier.in_block || same != *inputs {
        return false;
    }
    let known = inputs.known_dimensions;
    match inputs.run_mode {
        RunMode::PerformLayout => known.width.is_some() && known.height.is_some(),
        RunMode::ComputeSize => {
            let narrower = |width: f32| width < was && width < now;
            #[allow(clippy::float_cmp)] // the same width, not one near it
            let equal = was == now;
            equal
                || earlier
                    .answered
                    .is_some_and(|answer| narrower(answer.width()))
        }
        RunMode::PerformHiddenLayout => false,
    }
}

#[cfg(test)]
#[path = "oof_reuse_tests.rs"]
mod tests;
