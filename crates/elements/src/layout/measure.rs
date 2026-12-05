//! Measuring an anonymous text box for Taffy: Parley lays the inline run
//! out at the width Taffy offers, at the display scale so line breaks
//! match what is drawn, and the size comes back in CSS pixels.

use taffy::{AvailableSpace, Size};
use vapors_text::{FontSystem, Layout, Shaped, Span, Style, fits};

use super::inline::InlineRun;

/// The size of `run`: its width is the widest line, or the fit-content
/// width when a definite width is offered (`measured_width`); its
/// height the sum of its lines.
pub(crate) fn measure_text(
    (fonts, cache): (&mut FontSystem, &mut super::TextCache),
    scale: f32,
    run: &InlineRun,
    known: Size<Option<f32>>,
    available: Size<AvailableSpace>,
) -> Size<f32> {
    let width = known.width.or(match available.width {
        AvailableSpace::Definite(width) => Some(width),
        AvailableSpace::MinContent => Some(0.0),
        AvailableSpace::MaxContent => None,
    });
    let layout = cache.layout(fonts, scale, run, width);
    // asked only of wrapped text whose unbroken width the wrap does not tell
    let unbroken = || {
        let unknown = !run.advances_forward();
        unknown.then(|| cache.layout(fonts, scale, run, None).width() / scale)
    };
    Size {
        width: known
            .width
            .unwrap_or_else(|| measured_width(&layout, scale, width, unbroken)),
        height: known.height.unwrap_or(layout.height() / scale),
    }
}

/// `layout`'s width in CSS pixels. Offered a definite `width`, it is
/// the fit-content width, min(max-content, max(min-content, `width`))
/// (CSS Sizing 3, 5.1), which is what Taffy's containers expect of a
/// leaf, and how Chromium sizes a shrink-to-fit box: wrapped text
/// measures the width, not its widest line. A line within the fit
/// slack of the width (`vapors_text::fits`) measures the width, not up
/// to 1/(64 * scale) px more.
///
/// Wrapped text whose x only grows along a line is wider unbroken than
/// the width, so its answer is the width and `unbroken` gives `None`
/// without a layout. Text a negative letter spacing can wrap short of
/// its own width gives its unbroken width, and the answer is no more
/// than that.
fn measured_width(
    layout: &Layout,
    scale: f32,
    width: Option<f32>,
    unbroken: impl FnOnce() -> Option<f32>,
) -> f32 {
    let widest_line = layout.width() / scale;
    match width {
        Some(width) if fits(layout.width(), width * scale) => {
            if wrapped(layout) {
                unbroken().map_or(width, |unbroken| widest_line.max(unbroken).min(width))
            } else {
                widest_line.min(width)
            }
        }
        _ => widest_line,
    }
}

/// Whether `layout` is on more than one line, which today only the
/// width it was offered can cause. A layout on more than one line with
/// a forced break is refused: lines a break forced could all be
/// narrower than the width, and the fit-content width would then be
/// the longest of them, which this does not measure (`br` arrives in
/// F2d, `tags.rs`; the work that lets a forced break in decides this
/// case). One line ending at a forced break is not refused: its width
/// is its own.
fn wrapped(layout: &Layout) -> bool {
    let wrapped = layout.lines().nth(1).is_some();
    assert!(
        !(wrapped && layout.has_forced_break()),
        "a forced line break reached measured_width, which takes every break for a wrap: \
         measure the longest forced line (crates/elements/src/layout/measure.rs)"
    );
    wrapped
}

/// `run` laid out at `width` CSS pixels (`None` never wraps): shaped
/// as [`text_shaped`], then broken.
#[cfg(test)]
pub(crate) fn text_layout(
    fonts: &mut FontSystem,
    scale: f32,
    run: &InlineRun,
    width: Option<f32>,
) -> Layout {
    text_shaped(fonts, scale, run).into_layout(width, run.style.align)
}

/// `run` shaped and not yet broken: the block's style, each inline
/// element's over its range. Text that is not visible is shaped in a
/// transparent ink, so it takes its space.
pub(crate) fn text_shaped(fonts: &mut FontSystem, scale: f32, run: &InlineRun) -> Shaped {
    let spans: Vec<Span<'static>> = run
        .spans
        .iter()
        .map(|span| Span {
            range: span.range.clone(),
            style: inked(span.style.for_layout(), span.visible),
        })
        .collect();
    let base = inked(run.style.for_layout(), run.visible);
    // Left to right only: right-to-left text is refused (`bidi`).
    let direction = vapors_text::parley::BaseDirection::Ltr;
    Shaped::new(fonts, &run.text, &base, &spans, scale, direction)
}

fn inked(style: Style<'static>, visible: bool) -> Style<'static> {
    if visible {
        return style;
    }
    Style {
        color: vapors_scene::Color::default(),
        ..style
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
