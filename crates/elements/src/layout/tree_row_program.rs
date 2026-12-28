//! A flex box in the row program's form laid out by the program's
//! arithmetic inside a box tree (E712): a node-free instance's template
//! rows, which a node-built row holds as region roots answered by the
//! same program (`region_row.rs`). An ask the program does not answer,
//! or a box outside the form, is left to Taffy.

use taffy::{Layout, LayoutInput, LayoutOutput, LayoutPartialTree, NodeId, Point, RunMode, Size};

use super::BoxTree;
use crate::layout::region::row::{Item, Shape};
use crate::layout::region_eval::RegionShared;

impl BoxTree<'_> {
    /// The program's answer for the row in `id`, its items' and texts'
    /// layouts written in a layout run as Taffy's would be.
    pub(super) fn row_program(&mut self, id: NodeId, inputs: &LayoutInput) -> Option<LayoutOutput> {
        let mut shared = RegionShared {
            fonts: &mut *self.fonts,
            cache: &mut *self.cache,
            scale: self.scale,
            calcs: self.calcs,
            lanes_enabled: false,
        };
        let (shape, _) = Shape::of_at(&self.boxes, usize::from(id), &mut shared)?;
        let answer = shape.answer(inputs).ok()?;
        if inputs.run_mode == RunMode::PerformLayout {
            self.write_items(&answer.items);
            #[cfg(feature = "e712-diag")]
            crate::dom_keyed::instance::PROGRAM_RUNS.with(|runs| runs.set(runs.get() + 1));
        }
        Some(answer.output)
    }

    /// Each item at its place and size with its padding, its text at
    /// its inset in it at the text's measure: what the nested record
    /// reads of them (location, size, padding; an item in the form has
    /// no border).
    fn write_items(&mut self, items: &[Item]) {
        for (order, item) in (0u32..).zip(items) {
            let layout = Layout {
                order,
                location: Point {
                    x: item.location[0],
                    y: item.location[1],
                },
                size: Size {
                    width: item.size[0],
                    height: item.size[1],
                },
                padding: taffy::Rect {
                    left: item.padding[0],
                    right: item.padding[1],
                    top: item.padding[2],
                    bottom: item.padding[3],
                },
                ..Layout::new()
            };
            self.set_unrounded_layout(NodeId::from(item.at), &layout);
            if let Some((text, [width, height])) = item.text {
                let layout = Layout {
                    location: Point {
                        x: item.inset[0],
                        y: item.inset[1],
                    },
                    size: Size { width, height },
                    ..Layout::new()
                };
                self.set_unrounded_layout(NodeId::from(text), &layout);
            }
        }
    }
}
