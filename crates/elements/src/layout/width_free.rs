//! A box's answer kept when only its parent's width changes. Taffy's
//! cache matches its inputs exactly, so a narrowing misses every box
//! under the resized one, though a box sized by its own content that
//! fitted its space answers the same at any wider space. Such an answer
//! is stored under a width-free key: the inputs with the parent size and
//! the available width taken out. It is read back only while it still
//! fits the space offered, and stored so only when it did not fill the
//! space it was laid out in: content that was constrained, shrunk or
//! wrapped measures the whole space, and may grow on widening.
//!
//! The style half of the proof is `eligible`, at box build; any style
//! whose answer may read the parent's width is refused. A box's own
//! cache holds the entry, so every clear of its cache (a text, style or
//! class change, a rebuilt box) drops it too.

use taffy::{
    AvailableSpace, Cache, Display, FlexWrap, LayoutInput, LayoutOutput, Overflow, Position,
    RunMode, Size, Style,
};

/// Whether `style` cannot make a box's answer read its parent's width:
/// no percentage or calc length, nothing anchored to the right or
/// bottom, no auto margin, no growth, no wrapping, no grid, no aspect
/// ratio, nothing clipped.
pub(super) fn eligible(style: &Style) -> bool {
    !reads_parent_lengths(style)
        && placed_from_the_left(style)
        && style.flex_grow == 0.0
        && matches!(style.display, Display::Block | Display::Flex)
        && style.flex_wrap == FlexWrap::NoWrap
        && style.aspect_ratio.is_none()
        && style.overflow.x == Overflow::Visible
        && style.overflow.y == Overflow::Visible
}

/// Whether any length of `style` is a percentage, a calc or an auto
/// margin.
fn reads_parent_lengths(style: &Style) -> bool {
    let dimension = |v: taffy::Dimension| v.into_raw().uses_percentage();
    let length = |v: taffy::LengthPercentage| v.into_raw().uses_percentage();
    let auto = |v: taffy::LengthPercentageAuto| v.into_raw().uses_percentage();
    let margin = |v: taffy::LengthPercentageAuto| auto(v) || v.is_auto();
    let rect = |r: taffy::Rect<taffy::LengthPercentage>| [r.left, r.right, r.top, r.bottom];
    let sides = |r: taffy::Rect<taffy::LengthPercentageAuto>| [r.left, r.right, r.top, r.bottom];
    let limits = [style.min_size, style.max_size]
        .map(|s| [s.width, s.height])
        .concat();
    [style.size.width, style.size.height, style.flex_basis]
        .into_iter()
        .any(dimension)
        || [
            rect(style.padding),
            rect(style.border),
            [
                style.gap.width,
                style.gap.height,
                style.gap.width,
                style.gap.height,
            ],
        ]
        .concat()
        .into_iter()
        .any(length)
        || limits.into_iter().any(auto)
        || sides(style.inset).into_iter().any(auto)
        || sides(style.margin).into_iter().any(margin)
}

/// In flow (static, or relative from the left and top), or absolutely placed at a definite left and top with no
/// right or bottom.
fn placed_from_the_left(style: &Style) -> bool {
    match style.position {
        Position::Static => true,
        Position::Relative => style.inset.right.is_auto() && style.inset.bottom.is_auto(),
        // placed against the viewport, or by scrolling
        Position::Fixed | Position::Sticky => false,
        Position::Absolute => {
            !style.inset.left.is_auto()
                && !style.inset.top.is_auto()
                && style.inset.right.is_auto()
                && style.inset.bottom.is_auto()
        }
    }
}

/// A box whose answers may be width-free: its horizontal margins, which
/// its answer must leave room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Free {
    pub(super) margins: f32,
    pub(super) slack: f32,
}

impl Free {
    /// `style`'s, at `scale`: its margins are lengths (`eligible`).
    pub(super) fn of(style: &Style, scale: f32) -> Self {
        let length = |v: taffy::LengthPercentageAuto| v.into_raw().value();
        Self {
            margins: length(style.margin.left) + length(style.margin.right),
            // the text fit slack (measure.rs measured_width)
            slack: 1.0 / (64.0 * scale),
        }
    }

    /// Whether `output`, laid out for `input`, left room in the space it
    /// was offered beyond the fit slack: then it did not fill it.
    pub(super) fn unconstrained(self, input: &LayoutInput, output: &LayoutOutput) -> bool {
        self.room(input)
            .is_some_and(|room| output.size.width + self.margins < room - self.slack)
    }

    /// Whether `output` fits the space `input` offers.
    fn fits(self, input: &LayoutInput, output: &LayoutOutput) -> bool {
        self.room(input)
            .is_some_and(|room| output.size.width + self.margins < room)
    }

    /// The width `input` offers; none for a min-content or hidden ask.
    fn room(self, input: &LayoutInput) -> Option<f32> {
        if input.run_mode == RunMode::PerformHiddenLayout {
            return None;
        }
        match input.available_space.width {
            AvailableSpace::Definite(width) => Some(width),
            AvailableSpace::MaxContent => Some(f32::INFINITY),
            AvailableSpace::MinContent => None,
        }
    }

    /// The answer `cache` holds for `input` under the width-free key, if
    /// it fits.
    pub(super) fn lookup(self, cache: &mut Cache, input: &LayoutInput) -> Option<LayoutOutput> {
        self.room(input)?;
        cache
            .get(&key(input))
            .filter(|output| self.fits(input, output))
    }
}

/// `input` with the parent size and the available width taken out.
pub(super) fn key(input: &LayoutInput) -> LayoutInput {
    LayoutInput {
        parent_size: Size::NONE,
        available_space: Size {
            width: AvailableSpace::MaxContent,
            height: input.available_space.height,
        },
        ..*input
    }
}
