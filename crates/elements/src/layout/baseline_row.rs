//! Start-packed horizontal flex rows whose two text items fit at max-content.
//! Taffy establishes the baseline, overflow and positions on the first layout.
//! Only the outer width and the width of its out-of-flow positioning area vary.
use super::{boxes::Content, tree::BoxTree};
use taffy::{
    AlignItems, AvailableSpace, CompactLength, Dimension, Display, LayoutInput, LayoutOutput,
    NodeId, RequestedAxis, RunMode, Size, SizingMode, Style,
};

pub(super) struct Proof {
    minimum: f64,
    natural_widths: [f32; 2],
    height: f32,
    output: LayoutOutput,
}

impl BoxTree<'_> {
    #[allow(clippy::float_cmp)] // Changing the imposed height invalidates the prior baseline.
    pub(super) fn reuse_baseline_row(
        &mut self,
        id: NodeId,
        input: &LayoutInput,
    ) -> Option<LayoutOutput> {
        let proof = &mut self.boxes[usize::from(id)].baseline_row;
        let old = proof.as_ref()?;
        if let Some((w, h)) = dimensions(input)
            && h == old.height
            && f64::from(w) > old.minimum
        {
            let mut result = old.output.clone();
            result.size.width = w;
            result.oof_positioning_area.as_mut()?.size.width = w;
            self.boxes[usize::from(id)].baseline_row_reused = true;
            return Some(result);
        }
        // A generic pass can place the children differently, even when its caller asks only for size.
        *proof = None;
        None
    }

    pub(super) fn remember_baseline_row(
        &mut self,
        id: NodeId,
        input: &LayoutInput,
        output: &LayoutOutput,
    ) {
        if let Some(proof) = self.baseline_proof(usize::from(id), input, output) {
            self.boxes[usize::from(id)].baseline_row = Some(Box::new(proof));
        }
    }

    fn baseline_proof(
        &mut self,
        slot: usize,
        input: &LayoutInput,
        output: &LayoutOutput,
    ) -> Option<Proof> {
        let (w, h) = dimensions(input)?;
        let node = &self.boxes[slot];
        let &[a, b] = node.children.as_slice() else {
            return None;
        };
        let gap = row_gap(&node.style, h)?;
        let area = output.oof_positioning_area.as_ref()?;
        if area.size != output.size
            || area.offset != taffy::Point::ZERO
            || output.size
                != (Size {
                    width: w,
                    height: h,
                })
            || !output.oof_candidates.is_empty()
            || !node.hoisted.is_empty()
        {
            return None;
        }
        let a = self.natural_label(a)?;
        let b = self.natural_label(b)?;
        // Strictly enough room in both summation orders used for flex free
        // space. Round up an f32 ULP so a borderline fit goes through Taffy.
        let minimum = f64::from((a + b + gap).next_up()).max(f64::from((a + gap + b).next_up()));
        (f64::from(w) > minimum).then(|| Proof {
            minimum,
            natural_widths: [a, b],
            height: h,
            output: output.clone(),
        })
    }

    /// A descendant has just given its old answers, including its final layout.
    /// Omitted flex layouts imposed the same natural widths and baseline on the
    /// labels. Recheck their current styles, single-line shape and natural
    /// widths before allowing the row's cached answers to survive the edit.
    pub(super) fn labels_still_fit(&mut self, slot: usize) -> bool {
        let row = &self.boxes[slot];
        let (Some(proof), &[first, second]) = (&row.baseline_row, row.children.as_slice()) else {
            return false;
        };
        let [a, b] = proof.natural_widths;
        self.natural_label(first) == Some(a) && self.natural_label(second) == Some(b)
    }

    #[allow(clippy::float_cmp)] // A shrunk label cannot establish the natural-width proof.
    fn natural_label(&mut self, slot: usize) -> Option<f32> {
        let label = &self.boxes[slot];
        let &[leaf] = label.children.as_slice() else {
            return None;
        };
        let expected = Style {
            display: Display::Block,
            box_sizing: label.style.box_sizing,
            ..Style::default()
        };
        if *label.style != expected || !label.hoisted.is_empty() || label.natural.is_some() {
            return None;
        }
        let leaf = &self.boxes[leaf];
        let Content::Text(run) = &leaf.content else {
            return None;
        };
        if !run.spans.is_empty() || !run.advances_forward() {
            return None;
        }
        let layout = self.cache.layout(self.fonts, self.scale, run, None);
        let width = layout.width() / self.scale;
        (width.is_finite()
            && width > 0.
            && label.layout.size.width == width
            && layout.lines().nth(1).is_none())
        .then_some(width)
    }
}

fn row_gap(style: &Style, height: f32) -> Option<f32> {
    let gap = style.gap.width.into_raw();
    let wanted = Style {
        display: Display::Flex,
        box_sizing: style.box_sizing,
        align_items: AlignItems::BASELINE,
        gap: style.gap,
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(height),
        },
        ..Style::default()
    };
    (style == &wanted
        && gap.tag() == CompactLength::LENGTH_TAG
        && gap.value().is_finite()
        && gap.value() >= 0.)
        .then(|| gap.value())
}

fn dimensions(inputs: &LayoutInput) -> Option<(f32, f32)> {
    let (w, h) = (
        inputs.known_dimensions.width?,
        inputs.known_dimensions.height?,
    );
    (inputs.run_mode == RunMode::PerformLayout
        && inputs.sizing_mode == SizingMode::InherentSize
        && inputs.axis == RequestedAxis::Both
        && inputs.known_dimensions_are_definite.width
        && inputs.known_dimensions_are_definite.height
        && inputs.available_space.width == AvailableSpace::Definite(w)
        && inputs.available_space.height == AvailableSpace::MaxContent
        && inputs.parent_size.width == Some(w)
        && w.is_finite()
        && h.is_finite()
        && w > 0.
        && h > 0.
        && !inputs.vertical_margins_are_collapsible.start
        && !inputs.vertical_margins_are_collapsible.end)
        .then_some((w, h))
}

#[cfg(test)]
#[path = "baseline_row_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "baseline_row_wpt_chromium.rs"]
mod chromium;

#[cfg(test)]
#[path = "baseline_row_wpt_tests.rs"]
mod wpt_tests;

#[cfg(test)]
#[path = "baseline_row_fit_tests.rs"]
mod fit_tests;
