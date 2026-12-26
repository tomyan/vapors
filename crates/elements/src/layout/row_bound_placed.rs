//! The children of a box as a row bound reads them: an anonymous text
//! box, an in-flow element, and an absolutely positioned one.

use taffy::{Display, Position, Style};
use vapors_dom::NodeId;

use super::edges::{border, inset, margins, own_edges};
use super::form::align_of;
use super::shape::{Align, Flow, Height, Own, Reach, Shape};
use super::{Bounder, Refused};
use crate::layout::Collector;
use crate::style::Used;

impl<'a> Bounder<'a> {
    /// The anonymous box of `run`, when it holds text.
    pub(super) fn text(&mut self, run: Collector, parent: &Used) -> Result<Option<Flow>, Refused> {
        let Some(run) = run.finish() else {
            return Ok(None);
        };
        if !run.spans.is_empty() {
            return Err("an inline element");
        }
        let style = run.style.for_layout();
        let bound = self
            .texts
            .bound(self.bundle, &run.text, &style, self.scale)?;
        #[allow(clippy::cast_precision_loss)] // a line count
        let lines = bound.max_lines as f32;
        let shape = Shape {
            height: Height::AtMost(lines * bound.line_height / self.scale),
            reach: Reach {
                ink_above: (bound.ink_above / self.scale).max(0.0),
                ink_below: (bound.ink_below / self.scale).max(0.0),
                ..Reach::default()
            },
        };
        Ok(Some(Flow {
            shape,
            margins: [0.0; 2],
            align: align_of(None, &parent.layout)?,
            text: true,
        }))
    }

    /// An in-flow child of a box styled `parent`.
    pub(super) fn flow(
        &mut self,
        child: NodeId,
        used: &'a Used,
        parent: &Style,
        own: &Own,
    ) -> Result<Flow, Refused> {
        let style = &*used.layout;
        let margins = margins(style)?;
        let flex = parent.display == Display::Flex;
        let align = if flex {
            align_of(Some(style), parent)?
        } else {
            Align::Start
        };
        // a flex row with a definite height stretches an auto item to
        // its content box less the item's margins
        let auto = own_edges(style)?.height.is_none();
        let stretched = (flex && auto && align == Align::Stretch)
            .then_some(own.height)
            .flatten()
            .map(|height| (height - own.top - own.bottom - margins[0] - margins[1]).max(0.0));
        Ok(Flow {
            shape: self.element(child, used, stretched, false)?,
            margins,
            align,
            text: false,
        })
    }

    /// The reach past the parent's box of an absolute child: its parent
    /// must be its containing block and have a definite height.
    pub(super) fn absolute(
        &mut self,
        child: NodeId,
        used: &'a Used,
        parent: &Style,
        own: &Own,
    ) -> Result<Reach, Refused> {
        let (Some(height), true) = (own.height, parent.position != Position::Static) else {
            return Err(
                "an absolute box whose containing block is not its parent at a definite height",
            );
        };
        let style = &*used.layout;
        let [margin_top, margin_bottom] = margins(style)?;
        let (top, bottom) = (inset(style.inset.top)?, inset(style.inset.bottom)?);
        // the containing block is the padding box
        let (block_top, block_bottom) = (
            border(parent.border.top)?,
            height - border(parent.border.bottom)?,
        );
        let auto = own_edges(style)?.height.is_none();
        let forced = match (top, bottom, auto) {
            (Some(top), Some(bottom), true) => Some(
                (block_bottom - block_top - top - bottom - margin_top - margin_bottom).max(0.0),
            ),
            _ => None,
        };
        let shape = self.element(child, used, forced, false)?;
        let most = shape.height.most();
        let (lo, hi) = match (top, bottom) {
            (Some(top), _) => {
                let lo = block_top + top + margin_top;
                (lo, lo + most)
            }
            (None, Some(bottom)) => {
                let hi = block_bottom - bottom - margin_bottom;
                (hi - most, hi)
            }
            (None, None) => return Err("an absolute box at its static position"),
        };
        Ok(Reach::of_child(lo, hi, height, shape.reach))
    }
}
