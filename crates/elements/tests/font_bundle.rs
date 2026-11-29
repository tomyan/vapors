//! CSS's generic families resolve through the document's font system
//! (action 56): `sans-serif` is the bundle's face for it, the default
//! for text that names no family; Geist by name stays Geist.

use crate::support;

use support::{element, text, viewport};
use vapors_elements::Document;
use vapors_text::fonts::{GEIST, GEIST_MONO};
use vapors_text::{FontBundle, FontSystem};

/// The width of "iiii" in a flex item, which takes its text's width,
/// in `css` under `fonts`.
fn width(fonts: FontSystem, css: &str) -> f32 {
    let mut doc = Document::new(fonts);
    let body = doc.body();
    let item = element(&mut doc, body, "div", "");
    text(&mut doc, item, "iiii");
    let sheet = format!("body {{ margin: 0; display: flex; }} div {{ {css} }}");
    doc.add_stylesheet("app.css", &sheet).expect("parses");
    let painted = doc.update(viewport(400.0, 100.0)).expect("updates");
    painted.border_box(item).expect("a box").width
}

const GEIST_BY_NAME: &str = "font-family: Geist;";
const GEIST_MONO_BY_NAME: &str = "font-family: 'Geist Mono';";

/// Geist Mono as sans-serif and Geist as monospace.
fn swapped() -> FontSystem {
    let bundle = FontBundle::new(&[GEIST_MONO], &[GEIST]).expect("fonts");
    FontSystem::bundle_only_with(bundle)
}

#[test]
fn text_naming_no_family_is_the_bundles_sans_serif() {
    // Given: Geist's i is narrower than Geist Mono's; each by name, which
    // the generics' binding does not touch
    let geist = width(FontSystem::bundle_only(), GEIST_BY_NAME);
    let mono = width(FontSystem::bundle_only(), GEIST_MONO_BY_NAME);
    assert!(geist < mono, "{geist} {mono}");

    // When
    let swapped = width(swapped(), "");

    // Then
    assert_eq!(swapped, mono);
}

#[test]
fn monospace_is_the_bundles_monospace() {
    // When
    let swapped = width(swapped(), "font-family: monospace;");

    // Then
    assert_eq!(swapped, width(FontSystem::bundle_only(), GEIST_BY_NAME));
}

#[test]
fn geist_by_name_is_geist_whatever_the_bundle() {
    // When
    let swapped = width(swapped(), GEIST_BY_NAME);

    // Then
    assert_eq!(
        swapped,
        width(FontSystem::bundle_only(), "font-family: Geist;")
    );
}
