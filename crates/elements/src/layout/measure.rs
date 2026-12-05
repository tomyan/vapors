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
    Size {
        width: known
            .width
            .unwrap_or_else(|| measured_width(&layout, scale, width)),
        height: known.height.unwrap_or(layout.height() / scale),
    }
}

/// `layout`'s width in CSS pixels. Offered a definite `width`, it is
/// the fit-content width (CSS Sizing 3, 5.1), which is what Taffy's
/// containers expect of a leaf: text the width wrapped measures that
/// width, as Chromium sizes a shrink-to-fit box, not its widest line. A
/// line within the fit slack of the width (`vapors_text::fits`)
/// measures the width, not up to 1/(64 * scale) px more.
fn measured_width(layout: &Layout, scale: f32, width: Option<f32>) -> f32 {
    let widest_line = layout.width() / scale;
    match width {
        Some(width) if fits(layout.width(), width * scale) => {
            if wrapped(layout) {
                width
            } else {
                widest_line.min(width)
            }
        }
        _ => widest_line,
    }
}

/// Whether `layout` is on more than one line, which today only the
/// width it was offered can cause, so its unbroken width is more than
/// that width and is not laid out to learn so. Refuses a forced break:
/// lines a break forced could all be narrower than the width, and the
/// fit-content width would then be the longest of them (`br` arrives in
/// F2d, `tags.rs`; the work that lets one in decides this case).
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
