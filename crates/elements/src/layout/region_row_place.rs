//! A row's placement arithmetic: its known size, its items placed
//! along the main axis and aligned across it, as taffy 0.15.1 places a
//! single-line flex row's items (`region_row.rs` names the functions).

use super::{
    AlignContentKeyword, AlignItemsKeyword, Answer, Baselines, Item, LayoutInput, LayoutOutput,
    NotAsked, OofPositioningArea, Point, Rect, RequestedAxis, Row, RunMode, Size, Sized,
    SizingMode, reach,
};

impl Row {
    /// The root's known size: what it is asked with, else its style's
    /// when the ask takes it (`styled_based_known_dimensions`).
    pub(super) fn known(&self, inputs: &LayoutInput) -> Size<Option<f32>> {
        let styled = if inputs.sizing_mode == SizingMode::InherentSize {
            self.size
        } else {
            Size::NONE
        };
        Size {
            width: inputs.known_dimensions.width.or(styled.width),
            height: inputs.known_dimensions.height.or(styled.height),
        }
    }

    /// The items placed in the root, or the root's size for a size
    /// query; left when the items are wider than the root's known width,
    /// where Taffy shrinks them.
    pub(super) fn placed(
        &self,
        items: &[Sized],
        known: Size<Option<f32>>,
        inputs: &LayoutInput,
    ) -> Result<Answer, NotAsked> {
        #[expect(clippy::cast_precision_loss, reason = "a row holds a handful of items")]
        let gaps = self.gap * (items.len() - 1) as f32;
        let content = gaps + items.iter().map(|item| item.main).sum::<f32>();
        let width = known.width.unwrap_or(content);
        if content > width {
            return Err(NotAsked);
        }
        let query = inputs.run_mode == RunMode::ComputeSize;
        if query && inputs.axis == RequestedAxis::Horizontal {
            let size = Size { width, height: 0.0 };
            return Ok(Answer::query(size));
        }
        let tallest = items.iter().map(|item| item.cross).fold(0.0, f32::max);
        let line = known.height.unwrap_or(tallest);
        let size = Size {
            width,
            height: line,
        };
        if query {
            return Ok(Answer::query(size));
        }
        Ok(self.laid_out(items, size, width - content))
    }

    /// The layout run: each item after the last, the first after the
    /// free space its justification gives it.
    fn laid_out(&self, items: &[Sized], size: Size<f32>, free: f32) -> Answer {
        let first = match self.justify {
            AlignContentKeyword::End => free,
            AlignContentKeyword::Center => free / 2.0,
            _ => 0.0,
        };
        let (mut x, mut overflow, mut placed) = (0.0, Rect::ZERO, Vec::with_capacity(items.len()));
        for (order, item) in items.iter().enumerate() {
            x += if order == 0 { first } else { self.gap };
            let height = if item.stretches {
                size.height
            } else {
                item.cross
            };
            let y = self.cross_offset(size.height - height);
            let item_size = Size {
                width: item.main,
                height,
            };
            // what its text reaches in it, from its text's inset
            let own = item.text.map_or(Size::ZERO, |(_, [width, height])| Size {
                width: item.inset[0] + width,
                height: item.inset[1] + height,
            });
            let start = item.text.map_or([0.0; 2], |_| item.inset);
            overflow = overflow.union(reach(Point { x, y }, item_size, start, own));
            placed.push(Item {
                at: item.at,
                location: [x, y],
                size: [item.main, height],
                text: item.text,
                padding: item.padding,
                inset: item.inset,
            });
            x += item.main;
        }
        let first = &items[0];
        let top = placed[0].location[1];
        let baseline = top + first.baseline.unwrap_or(placed[0].size[1]);
        let mut output = LayoutOutput::from_sizes_and_baselines(
            size,
            overflow,
            Baselines::from_first(Some(baseline)),
        );
        output.oof_positioning_area = Some(OofPositioningArea {
            size,
            offset: Point::ZERO,
        });
        Answer {
            output,
            items: placed,
        }
    }

    /// Where an item with `free` cross space left sits in the line
    /// (`align_flex_items_along_cross_axis`).
    fn cross_offset(&self, free: f32) -> f32 {
        match self.cross {
            AlignItemsKeyword::End | AlignItemsKeyword::FlexEnd => free,
            AlignItemsKeyword::Center => free / 2.0,
            _ => 0.0,
        }
    }
}
