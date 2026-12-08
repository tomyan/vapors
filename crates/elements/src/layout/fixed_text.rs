//! Fixed flex text sites whose final layout is independent of the parent size.
//! Taffy's flex container resolves its padding, border, size and limits against
//! that size. Its anonymous text flex item resolves against the container.
use taffy::{
    Dimension, Display, LayoutInput, LengthPercentageAuto, Position, RunMode, Size, Style,
};

pub(super) fn independent(style: &Style) -> bool {
    let defaults: Style = Style::default();
    let auto = Size {
        width: LengthPercentageAuto::auto(),
        height: LengthPercentageAuto::auto(),
    };
    style.display == Display::Flex
        && style.flex_direction == taffy::FlexDirection::Row
        && style.position == Position::Static
        && style.padding == defaults.padding
        && style.border == defaults.border
        && style.margin == defaults.margin
        && style.min_size == auto
        && style.max_size == auto
        && style.aspect_ratio.is_none()
}

/// Only final cache keys change. Computation and recorded replay requests keep
/// the actual parent dimensions, including after a mutation makes the site ineligible.
pub(super) fn cache_key(eligible: bool, style: &Style, input: &LayoutInput) -> LayoutInput {
    if eligible
        && input.run_mode == RunMode::PerformLayout
        && input.known_dimensions_are_definite.width
        && input.known_dimensions_are_definite.height
        && let (Some(w), Some(h)) = (input.known_dimensions.width, input.known_dimensions.height)
        && w.is_finite()
        && h.is_finite()
        && w > 0.0
        && h > 0.0
        && style.size
            == (Size {
                width: Dimension::length(w),
                height: Dimension::length(h),
            })
    {
        return LayoutInput {
            parent_size: Size::NONE,
            ..*input
        };
    }
    *input
}
