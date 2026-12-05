//! An out-of-flow box asked again after its containing block changed
//! width, answered as it was asked before (docs/plans/
//! resize-keeps-styles.md, section 7). Taffy asks an absolute or fixed
//! box with its containing block's size and the width left of its
//! insets, and keys its cache on both, so every such box under a row
//! that follows the window misses on each width, and asks its children
//! with a new available width in turn. A box at a px `left` or `right`
//! that holds no percentage, and has room for its max-content width at
//! both widths, answers the same at both: its ask is replaced by the
//! earlier one it recorded (`LayoutBox::asked`), which Taffy's cache
//! answers.
//!
//! That a recorded answer was the max-content one is not read from the
//! answer alone: text that wrapped answers its widest line, and a
//! wrapping flex row with padding its longest line, both narrower than
//! the width they were given. The box is asked once for its size at a
//! max-content width (the probe, recorded like any ask), and a record
//! is evidence only when it answered that width.
//!
//! Three states: an ask the record shows equal is replaced; one it
//! shows nothing for, or a box the rule does not cover, is asked as
//! Taffy asked it. Never a guess.
//!
//! RELAXED: the rule rests on two properties of Taffy 0.15.1 that its
//! source shows and nothing proves (section 7.3): a box that answered
//! its max-content width at one definite width, with room, answers it
//! at any other with room; and a layout with both dimensions known
//! reads the available width and the parent size only for the box's
//! own percentages. The guards are the debug check's fresh layout,
//! which asks Taffy plainly (`layout_check.rs`, `Settling::reuse` off)
//! on every debug update, and the Chromium corpus taken through its
//! viewports (`elements-corpus/tests/corpus_resized.rs`). Both run in
//! debug builds and tests only: a release build has no guard, and a
//! wrong answer there is a wrong layout on screen. A Taffy
//! upgrade is the time to read both properties again:
//! `the_rule_was_read_against_this_taffy` fails until someone has.

use taffy::{AvailableSpace, CompactLength, LayoutInput, NodeId, Position, RunMode, Style};

use super::asked::Asked;
use super::boxes::LayoutBox;
use super::tree::BoxTree;

impl BoxTree<'_> {
    /// `inputs`, or the earlier ask of the box at `id` that stands for
    /// them.
    pub(super) fn as_asked_before(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutInput {
        if !self.reuse {
            return inputs;
        }
        let node = &self.boxes[usize::from(id)];
        if !fixes_one_edge(node) || !plain(&node.style) {
            return inputs;
        }
        let earlier: Vec<Asked> = node
            .asked
            .iter()
            .filter(|asked| alike(asked, &inputs))
            .copied()
            .collect();
        if earlier.is_empty() || !self.below_are_plain(&self.boxes[usize::from(id)]) {
            return inputs;
        }
        self.standing(id, &earlier, &inputs).unwrap_or(inputs)
    }

    /// The input of one of `earlier`, asks alike `inputs`, that is
    /// evidence for them. A layout is asked with both dimensions known
    /// and reads neither width: the first alike stands for every
    /// later one, so Taffy's cache, which keeps one layout, holds it. A size query needs the available
    /// widths equal, or the box's max-content width answered then and
    /// fitting both widths.
    fn standing(
        &mut self,
        id: NodeId,
        earlier: &[Asked],
        inputs: &LayoutInput,
    ) -> Option<LayoutInput> {
        let known = inputs.known_dimensions;
        match inputs.run_mode {
            RunMode::PerformLayout if known.width.is_some() && known.height.is_some() => {
                earlier.first().map(|asked| asked.input)
            }
            RunMode::ComputeSize => {
                let now = definite(inputs)?;
                let same = earlier
                    .iter()
                    .find(|asked| definite(&asked.input) == Some(now));
                same.or_else(|| self.at_max_content(id, earlier, (inputs, now)))
                    .map(|asked| asked.input)
            }
            RunMode::PerformLayout | RunMode::PerformHiddenLayout => None,
        }
    }

    /// The first of `earlier` that answered the box's max-content
    /// width with room for it, when `now` has room for it too. The
    /// box is asked for that width only when a record could be evidence.
    fn at_max_content<'a>(
        &mut self,
        id: NodeId,
        earlier: &'a [Asked],
        (inputs, now): (&LayoutInput, f32),
    ) -> Option<&'a Asked> {
        let fits = |asked: &&Asked| {
            let width = asked.answered.map(|answer| answer.width());
            width.is_some_and(|width| width <= now && Some(width) <= definite(&asked.input))
        };
        earlier.iter().find(fits)?;
        let most = self.lay_out(id, probe(inputs), None).size.width;
        #[allow(clippy::float_cmp)] // the same width from the same content, not one near it
        let at_most = |asked: &&Asked| asked.answered.is_some_and(|answer| answer.width() == most);
        earlier.iter().filter(fits).find(at_most)
    }

    /// Whether no box below `node` holds a percentage or a calc.
    fn below_are_plain(&self, node: &LayoutBox) -> bool {
        node.children.iter().all(|&child| {
            let child = &self.boxes[child];
            let style = &child.style;
            !grid(style) && plain(style) && plain_insets(style) && self.below_are_plain(child)
        })
    }
}

/// The definite available width of `input`, if it has one.
fn definite(input: &LayoutInput) -> Option<f32> {
    match input.available_space.width {
        AvailableSpace::Definite(width) => Some(width),
        AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
    }
}

/// `inputs` as a query of the box's max-content width: the same at
/// every width of the containing block, so Taffy's cache keeps it.
fn probe(inputs: &LayoutInput) -> LayoutInput {
    let mut probe = *inputs;
    probe.available_space.width = AvailableSpace::MaxContent;
    probe.parent_size.width = None;
    probe
}

/// Whether `earlier` is the ask `inputs` but for the available width
/// and the parent width, both available widths definite, outside a
/// block context.
fn alike(earlier: &Asked, inputs: &LayoutInput) -> bool {
    let mut same = earlier.input;
    same.available_space.width = inputs.available_space.width;
    same.parent_size.width = inputs.parent_size.width;
    let definite = definite(&earlier.input).is_some() && definite(inputs).is_some();
    definite && !earlier.in_block && same == *inputs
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
    let read = !grid(style) && node.natural.is_none() && style.aspect_ratio.is_none();
    out_of_flow && one_edge && read
}

/// Whether `style` is a grid container's: its tracks are sized from
/// the available width, and section 7.3 reads no grid code.
fn grid(style: &Style) -> bool {
    !matches!(
        style.display,
        taffy::Display::Block | taffy::Display::Flex | taffy::Display::None
    )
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

#[cfg(test)]
#[path = "oof_reuse_tests.rs"]
mod tests;
