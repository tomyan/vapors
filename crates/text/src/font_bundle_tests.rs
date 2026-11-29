//! A bundle takes each generic's files, refuses what is not a font, and
//! keeps Geist for a generic an app does not replace.

use super::*;
use crate::fonts::{GEIST, GEIST_MONO};

/// Which file each is, by its bytes, without printing them.
fn at(faces: &[&[u8]]) -> Vec<&'static str> {
    faces
        .iter()
        .map(|f| crate::font_test_names::name(f))
        .collect()
}

#[test]
fn a_bundle_binds_each_generic_to_the_files_it_was_given_regular_first() {
    // When
    let bundle = FontBundle::new(&[GEIST_MONO, GEIST], &[GEIST]).expect("fonts");

    // Then
    assert_eq!(
        at(bundle.faces(Generic::SansSerif)),
        at(&[GEIST_MONO, GEIST])
    );
    assert_eq!(at(&[bundle.primary(Generic::Monospace)]), at(&[GEIST]));
}

#[test]
fn a_generic_given_no_files_is_refused_naming_it() {
    // When
    let refused = FontBundle::new(&[GEIST], &[]);

    // Then
    assert_eq!(refused.err(), Some(FontBundleError::NoFaces("monospace")));
}

#[test]
fn a_file_that_is_not_a_font_is_refused_naming_its_generic_and_place() {
    // Given
    static NOT_A_FONT: &[u8] = b"not a font";

    // When
    let refused = FontBundle::new(&[GEIST, NOT_A_FONT], &[GEIST_MONO]);

    // Then
    let error = refused.expect_err("refused");
    assert_eq!(
        error,
        FontBundleError::NotAFont {
            generic: "sans-serif",
            index: 1
        }
    );
    assert_eq!(
        error.to_string(),
        "sans-serif's file 1 does not parse as a font"
    );
}

#[test]
fn the_default_bundle_is_geist_and_geist_mono() {
    // When
    let bundle = FontBundle::geist();

    // Then
    assert_eq!(at(bundle.faces(Generic::SansSerif)), at(&[GEIST]));
    assert_eq!(at(bundle.faces(Generic::Monospace)), at(&[GEIST_MONO]));
}

#[test]
fn replacing_one_generic_keeps_the_others_geist() {
    // When
    let sans = FontBundle::geist()
        .with_sans_serif(&[GEIST_MONO])
        .expect("a font");
    let mono = FontBundle::geist()
        .with_monospace(&[GEIST])
        .expect("a font");

    // Then
    let primaries =
        |b: &FontBundle| at(&[b.primary(Generic::SansSerif), b.primary(Generic::Monospace)]);
    assert_eq!(primaries(&sans), at(&[GEIST_MONO, GEIST_MONO]));
    assert_eq!(primaries(&mono), at(&[GEIST, GEIST]));
}
