//! What a text's lines and ink can reach, from its
//! characters and the bundle's faces alone: no font is selected, nothing
//! is shaped and no line is broken. Each number is read from the text
//! (Parley's own analysis, `parley_engine::Analyzer`, with the options a
//! layout gives it), the style, or a font table. A text this cannot
//! bound is refused with the reason, and its caller lays it out.

use rustc_hash::FxHashMap as HashMap;

use crate::font_bundle::FontBundle;
use crate::line_metrics::{baseline_below_top, device_metrics};
use crate::style::Style;
use crate::text_bound_faces::FaceSet;
use parley_engine::{Analysis, AnalysisOptions, Analyzer};

/// How many texts' line counts are kept before all are dropped. The
/// dashboard at 3,000 orders holds 6,344 distinct texts; ten times that
/// is kept, about 4 MB at 64 bytes a text.
const LINES_KEPT: usize = 65_536;

/// The reach of one text, in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextBound {
    /// The most lines it can break into, at any width.
    pub max_lines: usize,
    /// Each line's height.
    pub line_height: f32,
    /// How far its ink can reach above its first line's top.
    pub ink_above: f32,
    /// How far its ink can reach below its last line's bottom.
    pub ink_below: f32,
}

/// What a bound keeps from text to text: the analysis buffers, each
/// text's line count once analysed, each face list's tables once read,
/// and each style's vertical metrics once computed. The line counts are
/// dropped together once `LINES_KEPT` texts are held.
#[derive(Default)]
pub struct TextBounder {
    analyzer: Analyzer,
    analysis: Analysis,
    lines: HashMap<Box<str>, Result<usize, &'static str>>,
    faces: Vec<FaceSet>,
    verticals: HashMap<VerticalKey, Result<Vertical, &'static str>>,
    /// Texts analysed, not answered from `lines`.
    pub analysed: usize,
}

/// A style's vertical placement: the first face's address, the size,
/// the scale and the line height, bit for bit.
type VerticalKey = (usize, u32, u32, (u8, u32));

#[derive(Clone, Copy)]
struct Vertical {
    line_height: f32,
    baseline: f32,
}

impl TextBounder {
    /// The reach of `text` in `style`, laid out at `scale`.
    ///
    /// # Errors
    ///
    /// Why it is not known without a layout.
    pub fn bound(
        &mut self,
        bundle: &FontBundle,
        text: &str,
        style: &Style<'_>,
        scale: f32,
    ) -> Result<TextBound, &'static str> {
        let generic = style
            .family
            .generic()
            .ok_or("a family that is not a generic of the bundle")?;
        let faces = self.face_set(bundle.faces(generic))?;
        let (first, above, below) = (faces.files[0], faces.above, faces.below);
        if !faces.maps(text) {
            return Err("a character a bundled face does not map");
        }
        let vertical = self.vertical(bundle, style, scale, first)?;
        let size = style.size * scale;
        // `layout_ink.rs`: the font box grown by these per side
        let margin = size * 0.25 + 2.0;
        Ok(TextBound {
            max_lines: self.max_lines(text)?,
            line_height: vertical.line_height,
            ink_above: above * size + margin - vertical.baseline,
            ink_below: below * size + margin - (vertical.line_height - vertical.baseline),
        })
    }

    /// The set read from `faces`, read now when it is new.
    fn face_set(&mut self, faces: &[&'static [u8]]) -> Result<&FaceSet, &'static str> {
        let same = |set: &FaceSet| {
            set.files.len() == faces.len()
                && set
                    .files
                    .iter()
                    .zip(faces)
                    .all(|(&file, face)| file == face.as_ptr() as usize)
        };
        let at = if let Some(at) = self.faces.iter().position(same) {
            at
        } else {
            self.faces.push(FaceSet::read(faces)?);
            self.faces.len() - 1
        };
        Ok(&self.faces[at])
    }

    /// `style`'s line height and baseline, computed once a style.
    fn vertical(
        &mut self,
        bundle: &FontBundle,
        style: &Style<'_>,
        scale: f32,
        first: usize,
    ) -> Result<Vertical, &'static str> {
        let height = match style.line_height {
            crate::style::LineHeight::Normal => (0, 0),
            crate::style::LineHeight::FontSizeRelative(factor) => (1, factor.to_bits()),
            crate::style::LineHeight::Px(px) => (2, px.to_bits()),
        };
        let key = (first, style.size.to_bits(), scale.to_bits(), height);
        *self.verticals.entry(key).or_insert_with(|| {
            let line_height = line_height(bundle, style, scale)?;
            let metrics = device_metrics(Some(bundle), &style.family, style.size, scale)
                .ok_or("no metrics for the family")?;
            Ok(Vertical {
                line_height,
                baseline: baseline_below_top(line_height, metrics.ascent, -metrics.descent),
            })
        })
    }

    /// One more than the soft wrap opportunities Parley's analysis
    /// marks: `overflow-wrap` is `normal` in every layout this crate
    /// builds (`style.rs` sets no wrap property), so a line breaks
    /// nowhere else. Analysed once a text.
    fn max_lines(&mut self, text: &str) -> Result<usize, &'static str> {
        if let Some(&lines) = self.lines.get(text) {
            return lines;
        }
        self.analysed += 1;
        let lines = self.analysed_lines(text);
        if self.lines.len() >= LINES_KEPT {
            self.lines.clear();
        }
        self.lines.insert(text.into(), lines);
        lines
    }

    fn analysed_lines(&mut self, text: &str) -> Result<usize, &'static str> {
        if text.is_empty() || text.chars().any(forces_break) {
            return Err("an empty text or a forced line break");
        }
        let options = AnalysisOptions {
            base_direction: parley::BaseDirection::Ltr,
            ..AnalysisOptions::default()
        };
        self.analyzer.analyze(text, &options, &mut self.analysis);
        let infos = self.analysis.char_info();
        if infos.len() != text.chars().count() {
            return Err("an analysis that is not one record a character");
        }
        let soft = infos
            .iter()
            .skip(1)
            .filter(|info| info.is_soft_wrap_opportunity())
            .count();
        Ok(soft + 1)
    }
}

/// UAX #14's mandatory break classes: BK, CR, LF, NL.
fn forces_break(c: char) -> bool {
    matches!(
        c,
        '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// The line height in whole device pixels; a fractional one is refused,
/// since how each line's edges are then rounded is the layout's.
fn line_height(bundle: &FontBundle, style: &Style<'_>, scale: f32) -> Result<f32, &'static str> {
    let device = match style
        .line_height
        .parley(Some(bundle), &style.family, style.size, scale)
    {
        parley::LineHeight::Absolute(px) => px * scale,
        parley::LineHeight::FontSizeRelative(factor) => factor * style.size * scale,
        parley::LineHeight::MetricsRelative(_) => return Err("a line height from font metrics"),
    };
    if device.fract() != 0.0 || device <= 0.0 {
        return Err("a line height that is not whole device pixels");
    }
    Ok(device)
}
