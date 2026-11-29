//! What a run of text looks like: family, size, weight, the OpenType
//! features the UI needs, and the ink colour.

use std::ops::Range;

use std::borrow::Cow;

use parley::setting::Tag;
use parley::{FontFamily, FontFeature, FontFeatures, FontVariation, FontVariations, StyleProperty};
use vapors_scene::Color;

use parley::fontique::GenericFamily;

use crate::font_bundle::{FontBundle, Generic};

/// Which family to shape with. The generics resolve through the font
/// system's bundle ([`FontBundle`](crate::FontBundle)); named families
/// through the font system: the bundle first, then system fonts on
/// native.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family<'a> {
    /// The bundled UI face, by name (the `geist` feature).
    #[cfg(feature = "geist")]
    Geist,
    /// The bundled monospace, by name (the `geist` feature).
    #[cfg(feature = "geist")]
    GeistMono,
    /// CSS's `sans-serif`: the bundle's face for it.
    SansSerif,
    /// CSS's `monospace`: the bundle's face for it.
    Monospace,
    /// A family by name, as the font declares it.
    Named(&'a str),
}

impl<'a> Family<'a> {
    fn parley(self) -> FontFamily<'a> {
        match self {
            #[cfg(feature = "geist")]
            Self::Geist => FontFamily::named(crate::fonts::GEIST_FAMILY),
            #[cfg(feature = "geist")]
            Self::GeistMono => FontFamily::named(crate::fonts::GEIST_MONO_FAMILY),
            Self::SansSerif => FontFamily::from(GenericFamily::SansSerif),
            Self::Monospace => FontFamily::from(GenericFamily::Monospace),
            Self::Named(name) => FontFamily::named(name),
        }
    }

    /// The bundle's generic this names, if it names one.
    pub(crate) fn generic(self) -> Option<Generic> {
        match self {
            Self::SansSerif => Some(Generic::SansSerif),
            Self::Monospace => Some(Generic::Monospace),
            #[cfg(feature = "geist")]
            Self::Geist | Self::GeistMono => None,
            Self::Named(_) => None,
        }
    }
}

/// A text style. Build one with [`Style::new`] and override fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Style<'a> {
    /// Font family.
    pub family: Family<'a>,
    /// Font size in logical pixels.
    pub size: f32,
    /// Weight on the `wght` axis, 100..900. Default 400.
    pub weight: f32,
    /// Optical size on the `opsz` axis; ignored by fonts without one.
    pub optical_size: Option<f32>,
    /// `tnum`: every figure takes the same advance. Default off.
    pub tabular_figures: bool,
    /// `kern`. Default on.
    pub kerning: bool,
    /// Line height. Default 1.2 times the font size.
    pub line_height: LineHeight,
    /// Extra space after each character, logical pixels. Default 0.
    pub letter_spacing: f32,
    /// Italic. A face with no italic of its own is slanted (see
    /// [`SYNTHETIC_SLANT`](crate::SYNTHETIC_SLANT)). Default off.
    pub italic: bool,
    /// Ink colour. Default opaque black.
    pub color: Color,
}

impl<'a> Style<'a> {
    /// The defaults above at `size` in `family`.
    #[must_use]
    pub fn new(family: Family<'a>, size: f32) -> Self {
        Self {
            family,
            size,
            weight: 400.0,
            optical_size: None,
            tabular_figures: false,
            kerning: true,
            line_height: LineHeight::FontSizeRelative(1.2),
            letter_spacing: 0.0,
            italic: false,
            color: Color::from_rgba8(0, 0, 0, 255),
        }
    }

    /// The Parley properties this style sets, at `scale` device pixels
    /// per CSS pixel; what a layout's builder and an editor's default
    /// style take. For a family other than a generic; a generic's
    /// `line-height: normal` needs the bundle
    /// ([`Style::properties_in`]).
    ///
    /// # Panics
    ///
    /// When the family is a generic and the line height is normal.
    #[must_use]
    pub fn properties(&self, scale: f32) -> Vec<StyleProperty<'a, Color>> {
        self.properties_with(None, scale)
    }

    /// As [`Style::properties`], a generic family's metrics from
    /// `bundle`, the font system's ([`FontSystem::bundle`](crate::FontSystem::bundle)).
    #[must_use]
    pub fn properties_in(&self, bundle: &FontBundle, scale: f32) -> Vec<StyleProperty<'a, Color>> {
        self.properties_with(Some(bundle), scale)
    }

    fn properties_with(
        &self,
        bundle: Option<&FontBundle>,
        scale: f32,
    ) -> Vec<StyleProperty<'a, Color>> {
        let line_height = self
            .line_height
            .parley(bundle, &self.family, self.size, scale);
        vec![
            StyleProperty::FontFamily(self.family.parley()),
            StyleProperty::FontSize(self.size),
            StyleProperty::FontWeight(parley::FontWeight::new(self.weight)),
            StyleProperty::FontVariations(FontVariations::List(Cow::Owned(self.variations()))),
            StyleProperty::FontFeatures(FontFeatures::List(Cow::Owned(self.features()))),
            StyleProperty::LineHeight(line_height),
            StyleProperty::LetterSpacing(self.letter_spacing),
            StyleProperty::FontStyle(if self.italic {
                parley::FontStyle::Italic
            } else {
                parley::FontStyle::Normal
            }),
            StyleProperty::Brush(self.color),
        ]
    }

    fn variations(&self) -> Vec<FontVariation> {
        let mut variations = vec![FontVariation::new(Tag::new(b"wght"), self.weight)];
        if let Some(opsz) = self.optical_size {
            variations.push(FontVariation::new(Tag::new(b"opsz"), opsz));
        }
        variations
    }

    fn features(&self) -> Vec<FontFeature> {
        vec![
            FontFeature::new(Tag::new(b"tnum"), u16::from(self.tabular_figures)),
            FontFeature::new(Tag::new(b"kern"), u16::from(self.kerning)),
        ]
    }
}

/// A style applied to a byte range of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Span<'a> {
    /// Byte range in the text.
    pub range: Range<usize>,
    /// The style for that range.
    pub style: Style<'a>,
}

/// The height of a line box, as CSS's `line-height` gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// `normal`: the font's ascent, descent and line gap.
    Normal,
    /// A unitless number: that many times the font size.
    FontSizeRelative(f32),
    /// A length, in logical pixels.
    Px(f32),
}

impl LineHeight {
    fn parley(
        self,
        bundle: Option<&FontBundle>,
        family: &Family<'_>,
        size: f32,
        scale: f32,
    ) -> parley::LineHeight {
        match self {
            Self::Normal => crate::line_metrics::normal(bundle, family, size, scale),
            Self::FontSizeRelative(factor) => parley::LineHeight::FontSizeRelative(factor),
            Self::Px(px) => parley::LineHeight::Absolute(px),
        }
    }
}
