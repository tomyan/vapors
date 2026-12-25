//! A box's answer kept when only its parent's width changes. Taffy's
//! cache matches its inputs exactly, so a narrowing misses every box
//! under the resized one, though a box sized by its own content that
//! fitted its space answers the same at any wider space. Such an answer
//! is stored under a width-free key as well as its exact one: the inputs
//! with the parent size taken out and any definite width made one (a
//! max-content ask keeps its own key). It is read back only while it still
//! fits the space offered, and stored so only when it did not fill the
//! space it was laid out in: content that was constrained, shrunk or
//! wrapped measures the whole space, and may grow on widening.
//!
//! The style half of the proof is `eligible`, at box build; any style
//! whose answer may read the parent's width is refused; `tree_width_free.rs`
//! applies it to the box and every box below it. The entries sit in the
//! box's `width_free_answers`, dropped with its exact answers
//! (`LayoutBox::clear_answers`: a text, style or class change, a rebuilt
//! box) and whenever a final layout is stored without them.

use taffy::{
    AvailableSpace, Display, FlexWrap, LayoutInput, LayoutOutput, Overflow, Position, RunMode,
    Size, Style,
};

use super::width_free_answers::WidthFreeAnswers;

/// Whether `style` cannot make a box's answer read its parent's width:
/// no percentage or calc length, nothing anchored to the right or
/// bottom, no auto margin, no growth, no wrapping, no grid, no aspect
/// ratio, nothing clipped. The `fit-content` keyword is accepted: it
/// resolves against the space offered, but to the max-content size
/// whenever that fits, the only case read back.
///
/// Some of these are defence only. A percentage width or flex-basis, a
/// growing item and a right anchor are resolved by the parent into the
/// size it gives the box, or the place it puts it, before the box is
/// asked, so the key already differs; no test fails without those
/// refusals (a mutant removing the growth, right-anchor or overflow
/// refusal survives). They stay refused until a test shows
/// a box is safe with them. Percentages the box resolves itself
/// (padding, border, gap, margin, insets, min and max sizes) read the
/// parent size the width-free key drops, and are caught.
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

/// Whether any length of `style` is a percentage, a calc, an auto
/// margin or a negative one. Taffy offers a child the room left after
/// its margins and `Free` takes them off again, which refuses more than
/// needed for a positive margin but would admit an answer wider than
/// its room for a negative one.
fn reads_parent_lengths(style: &Style) -> bool {
    let dimension = |v: taffy::Dimension| v.into_raw().uses_percentage();
    let length = |v: taffy::LengthPercentage| v.into_raw().uses_percentage();
    let auto = |v: taffy::LengthPercentageAuto| v.into_raw().uses_percentage();
    let margin =
        |v: taffy::LengthPercentageAuto| auto(v) || v.is_auto() || v.into_raw().value() < 0.0;
    let rect = |r: taffy::Rect<taffy::LengthPercentage>| [r.left, r.right, r.top, r.bottom];
    let sides = |r: taffy::Rect<taffy::LengthPercentageAuto>| [r.left, r.right, r.top, r.bottom];
    let limits = [style.min_size, style.max_size]
        .map(|s| [s.width, s.height])
        .concat();
    [style.size.width, style.size.height, style.flex_basis]
        .into_iter()
        .any(dimension)
        || [rect(style.padding), rect(style.border)]
            .concat()
            .into_iter()
            .chain([style.gap.width, style.gap.height])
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
/// its answer must leave room for, and the text fit slack at its scale,
/// which a stored answer must leave beyond that.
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
            // the text fit slack (measure.rs measured_width), as
            // defence: a text leaf within it measures the width offered
            // exactly, which `unconstrained`'s `<` refuses already
            slack: 1.0 / (64.0 * scale),
        }
    }

    /// Whether `output`, laid out for `input`, left room in the space it
    /// was offered beyond the fit slack: then it did not fill it.
    pub(super) fn unconstrained(self, input: &LayoutInput, output: &LayoutOutput) -> bool {
        room(input).is_some_and(|room| output.size.width + self.margins < room - self.slack)
    }

    /// Whether `output` fits the space `input` offers.
    fn fits(self, input: &LayoutInput, output: &LayoutOutput) -> bool {
        room(input).is_some_and(|room| output.size.width + self.margins < room)
    }

    /// The answer `answers` holds for `input` under the width-free key,
    /// if it fits.
    pub(super) fn lookup(
        self,
        answers: &WidthFreeAnswers,
        input: &LayoutInput,
    ) -> Option<LayoutOutput> {
        room(input)?;
        answers
            .get(&key(input))
            .filter(|output| self.fits(input, output))
    }
}

/// The width `input` offers; none for a min-content or hidden ask.
fn room(input: &LayoutInput) -> Option<f32> {
    if input.run_mode == RunMode::PerformHiddenLayout {
        return None;
    }
    match input.available_space.width {
        AvailableSpace::Definite(width) => Some(width),
        AvailableSpace::MaxContent => Some(f32::INFINITY),
        AvailableSpace::MinContent => None,
    }
}

/// `input` with the parent size taken out and every definite available
/// width made one, infinite: a max-content ask keeps its own key, as
/// Taffy can answer it otherwise than any definite width (a flex
/// container sizes itself from its items' bases under a definite width
/// and from their content under max-content, flexbox.rs
/// `determine_container_main_size`). An ask that is itself definite and
/// infinite fits any answer, so it shares the key consistently.
///
/// # Panics
///
/// On an ask `room` refuses: Taffy keys a definite infinite width as it
/// keys min-content (cache.rs `available_space_cache_key`), so a
/// min-content ask would read definite answers.
pub(super) fn key(input: &LayoutInput) -> LayoutInput {
    assert!(
        room(input).is_some(),
        "width_free::key: a min-content or hidden ask has no width-free key; check room() first"
    );
    let width = match input.available_space.width {
        AvailableSpace::Definite(_) => AvailableSpace::Definite(f32::INFINITY),
        kind => kind,
    };
    LayoutInput {
        parent_size: Size::NONE,
        available_space: Size {
            width,
            height: input.available_space.height,
        },
        ..*input
    }
}

#[cfg(test)]
thread_local! {
    /// Test builds only: whether width-free answers are switched off, so
    /// a test's fresh page is laid out without them (`without`).
    static SWITCHED_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether width-free answers are switched off: never outside tests.
pub(super) fn switched_off() -> bool {
    #[cfg(test)]
    return SWITCHED_OFF.get();
    #[cfg(not(test))]
    false
}

/// Runs `run` with width-free answers switched off, on again after,
/// even if it panics: the oracle the width-free tests compare with.
#[cfg(test)]
pub(super) fn without<T>(run: impl FnOnce() -> T) -> T {
    struct On;
    impl Drop for On {
        fn drop(&mut self) {
            SWITCHED_OFF.set(false);
        }
    }
    SWITCHED_OFF.set(true);
    let _on = On;
    run()
}
