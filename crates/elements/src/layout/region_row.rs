//! The row program (E559 arch, slice 2): a region whose root is a
//! single-line flex row of items that neither grow nor carry box
//! decoration of their own is answered by arithmetic on its texts'
//! measures, with no box tree and no Taffy run. The arithmetic is taffy
//! 0.15.1's for this form (`compute/flexbox.rs`: `compute_flexbox_layout`,
//! `determine_container_main_size`, `distribute_remaining_free_space`,
//! `calculate_flex_item`). A root or an ask outside the form is left to
//! the nested evaluator (`region_nested.rs`), and the debug build's
//! fresh layout evaluates every region with the nested evaluator, so
//! each program answer is compared with it (`region_fresh_check.rs`).

use taffy::{
    AlignContentKeyword, AlignItemsKeyword, AvailableSpace, Baselines, LayoutInput, LayoutOutput,
    OofPositioningArea, Point, Rect, RequestedAxis, RunMode, Size, SizingMode,
};

use crate::layout::layout_box::{Content, LayoutBox};
use crate::layout::measure::measure_text;
use crate::layout::region_eval::RegionShared;

#[path = "region_row_form.rs"]
mod form;
use form::{ItemForm, Row, item_form};
pub(crate) use form::{in_form, root_in_form};

/// The row program does not answer this ask of a root in its form: a
/// min-content width, or items wider than the root, which Taffy shrinks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotAsked;

/// One item of the row as laid out: its box's index among the members'
/// boxes, its place and size in the root, and its text's box when it
/// holds one (index, size, first baseline).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub(crate) at: usize,
    pub(crate) location: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) text: Option<(usize, [f32; 2])>,
}

/// The root's answer, and in a layout run where each item is.
pub(crate) struct Answer {
    pub(crate) output: LayoutOutput,
    pub(crate) items: Vec<Item>,
}

/// An item before it is placed: its main size, its own cross size, its
/// text's box and first baseline, and whether it stretches.
#[derive(Clone, Copy)]
struct Sized {
    at: usize,
    main: f32,
    cross: f32,
    text: Option<(usize, [f32; 2])>,
    baseline: Option<f32>,
    stretches: bool,
}

/// A root in the form, read once from its members' boxes: what the
/// program needs to answer any ask of it, for as long as its box is not
/// built again (a change under a region builds its root's box again,
/// `region_marks.rs`; a change of scale builds every box, `keep.rs`).
pub(crate) struct Shape {
    row: Row,
    items: Vec<Sized>,
    /// The root's size at the layout run its standing record was
    /// written from, when the program wrote it: a layout run at the same
    /// size places every item where the record has it.
    pub(crate) recorded: Option<Size<f32>>,
}

impl Shape {
    /// The shape of the root in `boxes[0]`, its members' boxes after it,
    /// when they are a row in the form.
    pub(crate) fn of(boxes: &[LayoutBox], shared: &mut RegionShared<'_>) -> Option<Self> {
        let (shape, next) = Self::of_at(boxes, 0, shared)?;
        (next == boxes.len()).then_some(shape)
    }

    /// The shape of the row in `boxes[root]`, its items' boxes straight
    /// after it, and the slot after its last: a row inside a larger tree
    /// (a node-free instance's, E712) as well as a region's root.
    pub(crate) fn of_at(
        boxes: &[LayoutBox],
        root: usize,
        shared: &mut RegionShared<'_>,
    ) -> Option<(Self, usize)> {
        let root_box = &boxes[root];
        let row = Row::of(root_box)?;
        let mut items = Vec::with_capacity(root_box.children.len());
        let mut next = root + 1;
        for &at in &root_box.children {
            let item = sized(boxes, at, row.stretch, shared)?;
            // the record lists members and runs in slot order: each item's
            // box follows the last item's, its text straight after it
            let in_order = at == next && item.text.is_none_or(|(text, _)| text == at + 1);
            if !in_order {
                return None;
            }
            next = at + 1 + usize::from(item.text.is_some());
            items.push(item);
        }
        let shape = Self {
            row,
            items,
            recorded: None,
        };
        Some((shape, next))
    }

    /// How many items were sized to make the shape.
    pub(crate) fn items(&self) -> usize {
        self.items.len()
    }

    /// The root's layout for `inputs`, or `NotAsked`.
    pub(crate) fn answer(&self, inputs: &LayoutInput) -> Result<Answer, NotAsked> {
        let known = self.row.known(inputs);
        if inputs.run_mode == RunMode::ComputeSize
            && let Some(output) = sized_without_items(known, inputs.axis)
        {
            return Ok(Answer {
                output,
                items: Vec::new(),
            });
        }
        if inputs.available_space.width == AvailableSpace::MinContent && known.width.is_none() {
            return Err(NotAsked);
        }
        self.row.placed(&self.items, known, inputs)
    }
}

/// A size query both of whose answers are known before any item is
/// read (`compute_flexbox_layout`'s early returns).
fn sized_without_items(known: Size<Option<f32>>, axis: RequestedAxis) -> Option<LayoutOutput> {
    match (known.width, known.height) {
        (Some(width), Some(height)) => Some(LayoutOutput::from_outer_size(Size { width, height })),
        (Some(width), None) if axis == RequestedAxis::Horizontal => {
            Some(LayoutOutput::from_outer_size(Size { width, height: 0.0 }))
        }
        _ => None,
    }
}

impl Row {
    /// The root's known size: what it is asked with, else its style's
    /// when the ask takes it (`styled_based_known_dimensions`).
    fn known(&self, inputs: &LayoutInput) -> Size<Option<f32>> {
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
    fn placed(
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
            let own = item
                .text
                .map_or(Size::ZERO, |(_, [width, height])| Size { width, height });
            overflow = overflow.union(reach(Point { x, y }, item_size, own));
            placed.push(Item {
                at: item.at,
                location: [x, y],
                size: [item.main, height],
                text: item.text,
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

impl Answer {
    fn query(size: Size<f32>) -> Self {
        Self {
            output: LayoutOutput::from_outer_size(size),
            items: Vec::new(),
        }
    }
}

/// What a box at `location`, `size` large, whose own scrollable
/// overflow runs from its origin to `own`, adds to its parent's
/// (`compute_scrollable_overflow_contribution`, overflow visible). An
/// item holding a text overflows by the text's box, which sits at the
/// item's origin; an item holding nothing has none.
fn reach(location: Point<f32>, size: Size<f32>, own: Size<f32>) -> Rect<f32> {
    let end = Size {
        width: size.width.max(own.width),
        height: size.height.max(own.height),
    };
    if end.width <= 0.0 || end.height <= 0.0 {
        return Rect::ZERO;
    }
    Rect {
        left: location.x,
        right: location.x + end.width,
        top: location.y,
        bottom: location.y + end.height,
    }
}

/// The item in `boxes[at]` sized, when it is in the form: a text item
/// by its text's max-content measure.
fn sized(
    boxes: &[LayoutBox],
    at: usize,
    stretch: bool,
    shared: &mut RegionShared<'_>,
) -> Option<Sized> {
    match item_form(boxes, at)? {
        ItemForm::Fixed { main, cross } => Some(Sized {
            at,
            main,
            cross,
            text: None,
            baseline: None,
            stretches: false,
        }),
        ItemForm::Text(text) => {
            let Content::Text(run) = &boxes[text].content else {
                return None;
            };
            let (measure, baseline) = measure_text(
                (&mut *shared.fonts, &mut *shared.cache),
                shared.scale,
                run,
                Size::NONE,
                Size {
                    width: AvailableSpace::MaxContent,
                    height: AvailableSpace::MaxContent,
                },
            );
            Some(Sized {
                at,
                main: measure.width,
                cross: measure.height,
                text: Some((text, [measure.width, measure.height])),
                baseline,
                stretches: stretch,
            })
        }
    }
}
