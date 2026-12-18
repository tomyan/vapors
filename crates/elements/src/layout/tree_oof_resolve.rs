//! What a simple absolute box's style resolves to, as Taffy's
//! `layout_oof_box` resolves it (`tree_oof.rs`), and the asks placing
//! it makes.

use taffy::{
    AvailableSpace, BoxSizing, CompactLength, Dimension, LayoutInput, Line, MaybeMath, Point, Rect,
    RequestedAxis, RunMode, Size, SizingMode, Style,
};

/// What placing a simple absolute box reads from its style, resolved
/// as `layout_oof_box` resolves it.
pub(super) struct Resolved {
    /// `left` and `top`.
    pub(super) inset: Point<f32>,
    pub(super) margin: Rect<f32>,
    pub(super) padding: Rect<f32>,
    pub(super) border: Rect<f32>,
    /// The border-box size the style gives, at least the padding and
    /// border.
    pub(super) known: Size<Option<f32>>,
    /// The padding and border: the min size of a box whose min size is
    /// auto.
    pub(super) min: Size<Option<f32>>,
    pub(super) available: Size<AvailableSpace>,
}

/// Whether placing a box styled `style` needs only `resolve`: lengths
/// throughout, `left` and `top` given, `right`, `bottom`, the min and
/// max sizes and the aspect ratio auto, and not a table.
pub(super) fn is_simple(style: &Style) -> bool {
    let length = |tag: usize| tag == CompactLength::LENGTH_TAG;
    let inset = style.inset;
    let auto_insets = inset.right.is_auto() && inset.bottom.is_auto();
    let given = length(inset.left.into_raw().tag()) && length(inset.top.into_raw().tag());
    let sizes = [style.size.width, style.size.height];
    let unbounded = [style.min_size, style.max_size]
        .iter()
        .all(|size| size.width.is_auto() && size.height.is_auto());
    auto_insets
        && given
        && unbounded
        && style.aspect_ratio.is_none()
        && !style.item_is_table
        && sizes.iter().all(|size| size.is_auto() || is_length(*size))
        && rect_tags(style).iter().all(|tag| length(*tag))
}

fn is_length(size: Dimension) -> bool {
    size.tag() == CompactLength::LENGTH_TAG
}

/// The tags of the margins, padding and border.
fn rect_tags(style: &Style) -> [usize; 12] {
    let (m, p, b) = (style.margin, style.padding, style.border);
    [
        m.left.into_raw().tag(),
        m.right.into_raw().tag(),
        m.top.into_raw().tag(),
        m.bottom.into_raw().tag(),
        p.left.into_raw().tag(),
        p.right.into_raw().tag(),
        p.top.into_raw().tag(),
        p.bottom.into_raw().tag(),
        b.left.into_raw().tag(),
        b.right.into_raw().tag(),
        b.top.into_raw().tag(),
        b.bottom.into_raw().tag(),
    ]
}

/// A simple box's style resolved against its containing block's area.
pub(super) fn resolve(style: &Style, area: Size<f32>) -> Resolved {
    let margin = style.margin.map(|value| value.into_raw().value());
    let padding = style.padding.map(|value| value.into_raw().value());
    let border = style.border.map(|value| value.into_raw().value());
    let padding_border = (padding + border).sum_axes();
    let sizing = if style.box_sizing == BoxSizing::ContentBox {
        padding_border
    } else {
        Size::ZERO
    };
    let size = style
        .size
        .map(|size| (!size.is_auto()).then(|| size.value()));
    let min = Size::NONE
        .or(padding_border.map(Some))
        .maybe_max(padding_border);
    let inset = Point {
        x: style.inset.left.into_raw().value(),
        y: style.inset.top.into_raw().value(),
    };
    let stretch = Size {
        width: stretch_fit(area.width, inset.x, margin.left + margin.right),
        height: stretch_fit(area.height, inset.y, margin.top + margin.bottom),
    };
    Resolved {
        inset,
        margin,
        padding,
        border,
        known: size.maybe_add(sizing).maybe_clamp(min, Size::NONE),
        min,
        available: stretch
            .maybe_clamp(min, Size::NONE)
            .map(AvailableSpace::Definite),
    }
}

/// The stretch-fit size in one axis of a box with its start inset
/// given and its end inset auto: what its containing block leaves past
/// the inset, less its margins, never below 0 (`OofAxis`).
fn stretch_fit(containing: f32, start: f32, margins: f32) -> f32 {
    let end = if containing < start {
        start
    } else {
        containing
    };
    (end - start - margins).max(0.0)
}

/// An ask of a placed box with `known` sizes: `layout_oof_box`'s
/// layout ask, which its size ask makes in `RunMode::ComputeSize`.
pub(super) fn layout_input(
    known: Size<Option<f32>>,
    resolved: &Resolved,
    area: Size<f32>,
) -> LayoutInput {
    LayoutInput {
        known_dimensions: known,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: area.map(Some),
        available_space: resolved.available,
        sizing_mode: SizingMode::ContentSize,
        axis: RequestedAxis::Both,
        run_mode: RunMode::PerformLayout,
        vertical_margins_are_collapsible: Line::FALSE,
    }
}
