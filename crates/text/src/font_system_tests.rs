//! The generic families shape and are placed with the bundle's faces;
//! Geist by name stays Geist whatever the bundle.

use super::*;
use crate::font_test_names::DROID;
use crate::fonts::{GEIST, GEIST_MONO};
use crate::{BaselineRule, Family, Layout, LayoutOptions, Style, baseline_rule, baseline_rule_in};

/// Which file `family`'s first run is in, laid out in `system`.
fn first_font(system: &mut FontSystem, family: Family<'_>) -> &'static str {
    let style = Style::new(family, 16.0);
    let layout = Layout::new(system, "iiii", &style, &LayoutOptions::default());
    crate::font_test_names::name(layout.runs()[0].font.data.data())
}

#[test]
fn sans_serif_and_monospace_shape_with_the_default_bundles_geist_faces() {
    // Given
    let mut system = FontSystem::bundle_only();

    // When
    let sans = first_font(&mut system, Family::SansSerif);
    let mono = first_font(&mut system, Family::Monospace);

    // Then
    assert_eq!((sans, mono), ("Geist", "Geist Mono"));
}

#[test]
fn a_replaced_generic_shapes_with_its_replacement_and_the_other_keeps_geist() {
    // Given: Geist Mono as sans-serif and Geist as monospace
    let bundle = FontBundle::new(&[GEIST_MONO])
        .and_then(|b| b.with_monospace(&[GEIST]))
        .expect("fonts");
    let mut system = FontSystem::bundle_only_with(bundle);

    // When
    let sans = first_font(&mut system, Family::SansSerif);
    let mono = first_font(&mut system, Family::Monospace);

    // Then
    assert_eq!((sans, mono), ("Geist Mono", "Geist"));
}

#[test]
fn geist_by_name_is_geist_whatever_the_bundle() {
    // Given
    let bundle = FontBundle::geist()
        .with_sans_serif(&[GEIST_MONO])
        .expect("a font");
    let mut system = FontSystem::bundle_only_with(bundle);

    // When
    let geist = first_font(&mut system, Family::Geist);

    // Then
    assert_eq!(geist, "Geist");
}

#[test]
fn a_generics_baseline_is_placed_by_its_bundle_face() {
    // Given: Droid's subset as sans-serif
    let bundle = FontBundle::geist()
        .with_sans_serif(&[DROID])
        .expect("a font");
    let style = Style::new(Family::SansSerif, 15.0);

    // When
    let rule = baseline_rule_in(&bundle, &style, &[], 1.0);

    // Then: 267 / 256 of 15 px above, 68 / 256 below
    let BaselineRule::Primary { ascent, descent } = rule.clone() else {
        panic!("unresolvable: {rule:?}");
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(
        near(ascent, 15.0 * 267.0 / 256.0) && near(descent, 15.0 * 68.0 / 256.0),
        "{rule:?}"
    );
}

#[test]
fn without_the_bundle_a_generics_baseline_is_unresolvable_naming_the_call_to_make() {
    // When
    let rule = baseline_rule(&Style::new(Family::SansSerif, 15.0), &[], 1.0);

    // Then
    let BaselineRule::Unresolvable(why) = rule else {
        panic!("resolved: {rule:?}");
    };
    assert!(why.contains("call baseline_rule_in"), "{why}");
}

#[test]
fn a_monospace_the_bundle_does_not_bind_has_an_unresolvable_baseline_naming_the_fix() {
    // Given
    let bundle = FontBundle::new(&[GEIST]).expect("a font");

    // When
    let rule = baseline_rule_in(&bundle, &Style::new(Family::Monospace, 15.0), &[], 1.0);

    // Then
    let BaselineRule::Unresolvable(why) = rule else {
        panic!("resolved: {rule:?}");
    };
    assert!(why.contains("FontBundle::with_monospace"), "{why}");
}

#[test]
fn a_layout_in_a_monospace_the_bundle_does_not_bind_is_refused_naming_the_fix() {
    // Given: no monospace bound, and line-height: normal
    let bundle = FontBundle::new(&[GEIST]).expect("a font");
    let mut system = FontSystem::bundle_only_with(bundle);
    let style = Style {
        line_height: crate::LineHeight::Normal,
        ..Style::new(Family::Monospace, 15.0)
    };

    // When
    let layout = Layout::new(&mut system, "let x = 1;", &style, &LayoutOptions::default());

    // Then: laid out, not panicking, and saying why it is not Chromium's
    let why = layout.baseline_refusal().expect("refused");
    assert!(why.contains("FontBundle::with_monospace"), "{why}");
}
