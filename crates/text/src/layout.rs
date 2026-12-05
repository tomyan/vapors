//! A laid-out paragraph: Parley's shaping, bidi and line breaking over
//! the [`FontSystem`], read out as placed glyphs for the renderer.

use vapors_scene::{Color, Rect};

use crate::baseline::{BaselineRule, line_shift};
use crate::font_system::FontSystem;
use crate::layout_runs::{glyph_runs, run_offset};
pub use crate::layout_types::{Align, Glyph, GlyphRun, LayoutOptions, LineInfo, PlacedGlyph};
use crate::shaped::Shaped;
use crate::style::{Span, Style};

/// A paragraph laid out by Parley, in device pixels.
pub struct Layout {
    inner: parley::Layout<Color>,
    text: String,
    scale: f32,
    runs: Vec<GlyphRun>,
    ink: Rect,
    /// What the lines' baselines are placed by.
    rule: BaselineRule,
}

impl Layout {
    /// Lay out `text` in one style.
    #[must_use]
    pub fn new(
        system: &mut FontSystem,
        text: &str,
        style: &Style<'_>,
        options: &LayoutOptions,
    ) -> Self {
        Self::styled(system, text, style, &[], options)
    }

    /// Lay out `text` in `base`, with `spans` overriding ranges of it.
    #[must_use]
    pub fn styled(
        system: &mut FontSystem,
        text: &str,
        base: &Style<'_>,
        spans: &[Span<'_>],
        options: &LayoutOptions,
    ) -> Self {
        Shaped::new(system, text, base, spans, options.scale, options.direction)
            .into_layout(options.width, options.align)
    }

    /// A paragraph Parley has broken into lines and aligned.
    pub(crate) fn broken(
        inner: parley::Layout<Color>,
        text: String,
        scale: f32,
        rule: BaselineRule,
    ) -> Self {
        let runs = glyph_runs(&inner, &rule);
        Self {
            inner,
            text,
            scale,
            ink: crate::layout_ink::ink(&runs),
            runs,
            rule,
        }
    }

    /// Why the lines keep Parley's baselines rather than Blink's, when
    /// they do (`baseline.rs`): a caller that must match Chromium
    /// refuses such a layout.
    #[must_use]
    pub fn baseline_refusal(&self) -> Option<&str> {
        match &self.rule {
            BaselineRule::Unresolvable(why) => Some(why),
            BaselineRule::Primary { .. } => None,
        }
    }

    /// Device pixels per logical pixel this was laid out at.
    #[must_use]
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Widest line, in device pixels.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.inner.width()
    }

    /// Height of all lines, in device pixels.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.inner.height()
    }

    /// Every pixel the glyphs can ink, device pixels from the layout
    /// origin: wider than the ink, never narrower (`layout_ink`).
    #[must_use]
    pub fn ink(&self) -> Rect {
        self.ink
    }

    /// Whether a line ends at a break the text forces (Parley's
    /// explicit break: a line feed, carriage return, U+2028 or U+2029),
    /// not one the width caused.
    #[must_use]
    pub fn has_forced_break(&self) -> bool {
        self.inner
            .lines()
            .any(|line| line.break_reason() == parley::BreakReason::Explicit)
    }

    /// The lines, top to bottom.
    pub fn lines(&self) -> impl Iterator<Item = LineInfo> + '_ {
        self.inner.lines().map(|line| LineInfo {
            text_range: line.text_range(),
            baseline: line.metrics().baseline + line_shift(&line, &self.rule, 1.0).unwrap_or(0.0),
            top: line.metrics().block_min_coord,
            height: line.metrics().block_max_coord - line.metrics().block_min_coord,
            advance: line.metrics().advance,
        })
    }

    /// The glyph runs, line by line, in visual order.
    #[must_use]
    pub fn runs(&self) -> &[GlyphRun] {
        &self.runs
    }

    /// Every glyph in visual order, line by line, with its run's details.
    pub fn glyphs(&self) -> impl Iterator<Item = PlacedGlyph<'_>> + '_ {
        self.runs.iter().flat_map(|run| {
            run.glyphs.iter().map(move |g| PlacedGlyph {
                font: &run.font,
                id: g.id,
                x: g.x,
                y: g.y,
                advance: g.advance,
                size: run.size,
                coords: &run.coords,
                skew: run.skew,
                color: run.color,
            })
        })
    }

    /// Left edge of the cluster containing byte `index`, in device pixels.
    ///
    /// # Panics
    ///
    /// If `index` is outside the text; that is a caller bug and the
    /// message says which byte.
    #[must_use]
    pub fn cluster_x(&self, index: usize) -> f32 {
        let cluster = parley::Cluster::from_byte_index(&self.inner, index)
            .unwrap_or_else(|| panic!("byte {index} is not in the layout's text"));
        let line = cluster.line();
        let run = cluster.run();
        let before: f32 = run
            .visual_clusters()
            .take_while(|c| c.text_range() != cluster.text_range())
            .map(|c| c.advance())
            .sum();
        line.metrics().offset + run_offset(&line, &run) + before
    }

    /// The text laid out.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Parley's layout, for details this type does not expose.
    #[must_use]
    pub fn inner(&self) -> &parley::Layout<Color> {
        &self.inner
    }
}

#[cfg(test)]
#[path = "layout_baseline_tests.rs"]
mod baseline_tests;

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "layout_breaks_tests.rs"]
mod breaks_tests;

#[cfg(test)]
#[path = "fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
#[path = "layout_forced_break_tests.rs"]
mod forced_break_tests;
