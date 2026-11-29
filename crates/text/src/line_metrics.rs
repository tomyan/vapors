//! `line-height: normal` as Chromium computes it: the primary font's
//! ascent, descent and line gap, each rounded to a whole device pixel
//! before they are added (Blink's `SimpleFontData` rounds them; with
//! zoom-for-DSF the font is sized in device pixels). Parley's own
//! `MetricsRelative(1.0)` adds them unrounded, which made a 15 px Geist
//! line 19.5 px tall where Chromium's is 19 (the F2c layout corpus).

use parley::LineHeight;
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::Metrics;

use crate::font_bundle::FontBundle;
use crate::style::Family;

/// The line height of `normal` for `family` at `size` logical pixels,
/// laid out at `scale`. Only the bundled faces are read here: a generic
/// from `bundle`, the font system's; a family by name keeps Parley's
/// unrounded metrics, since it is resolved by the font collection only
/// during layout.
///
/// # Panics
///
/// When `family` is a generic and there is no `bundle` to read it from
/// (a caller that should have passed the font system's), or `bundle`
/// does not bind it (`monospace` an app did not give, which the elements
/// crate refuses before layout).
pub(crate) fn normal(
    bundle: Option<&FontBundle>,
    family: &Family<'_>,
    size: f32,
    scale: f32,
) -> LineHeight {
    assert!(
        bundle.is_some() || family.generic().is_none(),
        "line-height: normal for {family:?} needs the font system's bundle; call Style::properties_in"
    );
    let unbound = family
        .generic()
        .filter(|&g| bundle.is_some_and(|b| b.primary(g).is_none()));
    assert!(
        unbound.is_none(),
        "line-height: normal for {family:?}, which the font system's bundle does not bind; give it with FontBundle::with_monospace, or refuse the text before layout as vapors-elements does"
    );
    let Some(metrics) = device_metrics(bundle, family, size, scale) else {
        return LineHeight::MetricsRelative(1.0);
    };
    let device = metrics.ascent.round() + (-metrics.descent).round() + metrics.leading.round();
    LineHeight::Absolute(device / scale)
}

/// The content area of `family` at `size`, laid out at `scale`: its
/// ascent and descent in logical pixels, each rounded to a whole device
/// pixel as Blink rounds them. An inline element's box is this tall
/// around the baseline. `None` for a family by name, whose font only
/// the layout resolves, and for a generic, whose face is the font
/// system's bundle's ([`content_area_in`]).
#[must_use]
pub fn content_area(family: &Family<'_>, size: f32, scale: f32) -> Option<(f32, f32)> {
    area(None, family, size, scale)
}

/// As [`content_area`], a generic's face from `bundle`, the font
/// system's ([`FontSystem::bundle`](crate::FontSystem::bundle)).
#[must_use]
pub fn content_area_in(
    bundle: &FontBundle,
    family: &Family<'_>,
    size: f32,
    scale: f32,
) -> Option<(f32, f32)> {
    area(Some(bundle), family, size, scale)
}

fn area(
    bundle: Option<&FontBundle>,
    family: &Family<'_>,
    size: f32,
    scale: f32,
) -> Option<(f32, f32)> {
    let metrics = device_metrics(bundle, family, size, scale)?;
    Some((
        metrics.ascent.round() / scale,
        (-metrics.descent).round() / scale,
    ))
}

/// How far below a line's top Blink puts its baseline, all in device
/// pixels: the font's `ascent` and `descent` each rounded, as
/// `SimpleFontData` rounds them, and the half-leading (the line's
/// `height` less the two, halved) floored, as Blink's layout
/// `FontHeight::AddLeading` floors it. A 10 px Geist line 12 px tall:
/// ascent 10.05 and descent 2.95 round to 10 and 3, (12 - 13) / 2 floors
/// to -1, so 9, where the unrounded 9.55 drew a pixel low (#368).
#[must_use]
pub fn baseline_below_top(height: f32, ascent: f32, descent: f32) -> f32 {
    let (ascent, descent) = (ascent.round(), descent.round());
    ascent + ((height - ascent - descent) / 2.0).floor()
}

pub(crate) fn device_metrics(
    bundle: Option<&FontBundle>,
    family: &Family<'_>,
    size: f32,
    scale: f32,
) -> Option<Metrics> {
    let bytes = face(bundle, family)?;
    let font =
        skrifa::FontRef::new(bytes).expect("bundled files parse (fonts.rs tests, FontBundle::new)");
    Some(Metrics::new(
        &font,
        Size::new(size * scale),
        LocationRef::default(),
    ))
}

/// The file whose metrics place `family`'s text, when it is bundled.
fn face(bundle: Option<&FontBundle>, family: &Family<'_>) -> Option<&'static [u8]> {
    match family {
        #[cfg(feature = "geist")]
        Family::Geist => Some(crate::fonts::GEIST),
        #[cfg(feature = "geist")]
        Family::GeistMono => Some(crate::fonts::GEIST_MONO),
        Family::SansSerif | Family::Monospace => bundle?.primary(family.generic()?),
        Family::Named(_) => None,
    }
}

// The tests read Geist's files.
#[cfg(all(test, feature = "geist"))]
mod tests {
    use super::*;
    use crate::font_test_names::DROID;

    fn droid_sans() -> FontBundle {
        FontBundle::geist()
            .with_sans_serif(&[DROID])
            .expect("a font")
    }

    #[test]
    fn a_generics_content_area_is_its_bundle_faces() {
        // Given: Droid's subset as sans-serif, Geist Mono kept
        let bundle = droid_sans();

        // When
        let sans = content_area_in(&bundle, &Family::SansSerif, 15.0, 1.0);
        let mono = content_area_in(&bundle, &Family::Monospace, 15.0, 1.0);

        // Then: 15.64 rounds to 16 where Geist Mono's 15.075 rounds to 15
        assert_eq!((sans, mono), (Some((16.0, 4.0)), Some((15.0, 4.0))));
    }

    #[test]
    fn a_generics_normal_line_height_is_its_bundle_faces() {
        // When
        let height = normal(Some(&droid_sans()), &Family::SansSerif, 15.0, 1.0);

        // Then: 16 above and 4 below, no gap
        assert_eq!(height, LineHeight::Absolute(20.0));
    }

    #[test]
    fn a_monospace_the_bundle_does_not_bind_has_no_content_area() {
        // Given
        let bundle = FontBundle::new(&[DROID]).expect("a font");

        // Then
        assert_eq!(
            content_area_in(&bundle, &Family::Monospace, 15.0, 1.0),
            None
        );
    }

    #[test]
    #[should_panic(expected = "which the font system's bundle does not bind")]
    fn a_normal_line_height_in_a_monospace_the_bundle_does_not_bind_is_refused() {
        // When
        normal(
            Some(&FontBundle::new(&[DROID]).expect("a font")),
            &Family::Monospace,
            15.0,
            1.0,
        );
    }

    #[test]
    fn without_the_bundle_a_generics_content_area_is_unknown() {
        // Then
        assert_eq!(content_area(&Family::SansSerif, 15.0, 1.0), None);
    }

    #[test]
    #[should_panic(expected = "needs the font system's bundle")]
    fn a_generics_normal_line_height_without_the_bundle_is_refused() {
        // When
        normal(None, &Family::Monospace, 15.0, 1.0);
    }

    #[test]
    fn geists_content_area_at_15px_is_15_above_and_4_below_the_baseline() {
        // When
        let area = content_area(&Family::Geist, 15.0, 1.0);

        // Then
        assert_eq!(area, Some((15.0, 4.0)));
    }

    #[test]
    fn a_named_familys_content_area_is_unknown_here() {
        // Then
        assert_eq!(content_area(&Family::Named("Inter"), 15.0, 1.0), None);
    }

    #[test]
    fn geist_at_15px_is_19px_tall_at_1x_as_in_chromium() {
        // Given: ascent 15.075 rounds to 15, descent 4.425 to 4, no gap
        let (size, scale) = (15.0, 1.0);

        // When
        let height = normal(None, &Family::Geist, size, scale);

        // Then
        assert_eq!(height, LineHeight::Absolute(19.0));
    }

    #[test]
    fn at_2x_the_rounding_is_in_device_pixels() {
        // Given: ascent 30.15 rounds to 30, descent 8.85 to 9
        let (size, scale) = (15.0, 2.0);

        // When
        let height = normal(None, &Family::Geist, size, scale);

        // Then
        assert_eq!(height, LineHeight::Absolute(19.5));
    }
}
