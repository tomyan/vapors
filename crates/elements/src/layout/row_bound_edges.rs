//! A style's vertical lengths as a row bound reads them: pixels, or
//! refused.

use taffy::{BoxSizing, Style};

use super::Refused;
use super::shape::Own;

/// A box's own edges and its border box height when its style gives one.
pub(super) fn own_edges(style: &Style) -> Result<Own, Refused> {
    let top = border(style.border.top)? + border(style.padding.top)?;
    let bottom = border(style.border.bottom)? + border(style.padding.bottom)?;
    let height = if style.size.height.is_auto() {
        None
    } else {
        let height = length(style.size.height.into_raw()).ok_or("a height that is not pixels")?;
        Some(match style.box_sizing {
            BoxSizing::BorderBox => height.max(top + bottom),
            BoxSizing::ContentBox => height + top + bottom,
        })
    };
    Ok(Own {
        top,
        bottom,
        height,
    })
}

/// A border or padding width in pixels.
pub(super) fn border(width: taffy::LengthPercentage) -> Result<f32, Refused> {
    length(width.into_raw()).ok_or("a border or padding that is not pixels")
}

/// The top and bottom margins in pixels, neither negative.
pub(crate) fn margins(style: &Style) -> Result<[f32; 2], Refused> {
    let one = |margin: taffy::LengthPercentageAuto| {
        length(margin.into_raw())
            .filter(|&px| px >= 0.0)
            .ok_or("a margin that is auto, negative or not pixels")
    };
    Ok([one(style.margin.top)?, one(style.margin.bottom)?])
}

/// An inset: `None` when auto, its pixels when a length.
pub(super) fn inset(inset: taffy::LengthPercentageAuto) -> Result<Option<f32>, Refused> {
    if inset.is_auto() {
        return Ok(None);
    }
    length(inset.into_raw())
        .map(Some)
        .ok_or("an inset that is not pixels")
}

/// `raw` in pixels when it is a plain length.
fn length(raw: taffy::CompactLength) -> Option<f32> {
    (raw.tag() == taffy::CompactLength::LENGTH_TAG).then(|| raw.value())
}

/// Whether any length of `style` is a `calc()`: a row holding one is
/// built, since a row laid out by itself (`layout/alone.rs`) has no
/// calcs to resolve it by.
pub(super) fn has_calc(style: &Style) -> bool {
    use taffy::{Dimension, LengthPercentage, LengthPercentageAuto};
    let (m, p, b, i) = (&style.margin, &style.padding, &style.border, &style.inset);
    let (least, most) = (style.min_size, style.max_size);
    let limits = [least.width, least.height, most.width, most.height];
    let autos = [
        m.left, m.right, m.top, m.bottom, i.left, i.right, i.top, i.bottom,
    ];
    let lengths = [
        p.left, p.right, p.top, p.bottom, b.left, b.right, b.top, b.bottom,
    ];
    let gaps = [style.gap.width, style.gap.height];
    let dimensions = [style.size.width, style.size.height, style.flex_basis];
    let autos = autos.into_iter().chain(limits);
    autos.map(LengthPercentageAuto::into_raw).any(is_calc)
        || lengths
            .into_iter()
            .chain(gaps)
            .map(LengthPercentage::into_raw)
            .any(is_calc)
        || dimensions.map(Dimension::into_raw).into_iter().any(is_calc)
}

fn is_calc(raw: taffy::CompactLength) -> bool {
    raw.is_plain_calc() || raw.is_fit_content_calc()
}

/// A box's border and padding at its top, when in pixels.
pub(crate) fn top_edge(style: &Style) -> Option<f32> {
    Some(border(style.border.top).ok()? + border(style.padding.top).ok()?)
}

/// A box's border box height when its style fixes it in pixels with no
/// limit and no vertical margin: what it adds to a stack of blocks,
/// with no margin to collapse.
pub(crate) fn fixed_height(style: &Style) -> Option<f32> {
    let unlimited = style.min_size.height.is_auto() && style.max_size.height.is_auto();
    let own = own_edges(style).ok()?;
    let bare = margins(style).ok()? == [0.0, 0.0] && style.aspect_ratio.is_none();
    own.height.filter(|_| unlimited && bare)
}
