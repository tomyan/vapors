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
