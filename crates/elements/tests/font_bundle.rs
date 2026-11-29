//! CSS's generic families resolve through the document's font system
//! (action 56): `sans-serif` is the bundle's face for it, the default
//! for text that names no family; Geist by name stays Geist.

use crate::support;

use support::{element, text, viewport};
use vapors_elements::Document;
use vapors_elements::ElementError;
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
    let bundle = FontBundle::new(&[GEIST_MONO])
        .and_then(|b| b.with_monospace(&[GEIST]))
        .expect("fonts");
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

/// A document whose bundle gives sans-serif and no monospace, with a
/// `div.code` in monospace holding a `span`, and a `p` in sans-serif.
fn without_monospace() -> Document {
    let fonts = FontSystem::bundle_only_with(FontBundle::new(&[GEIST]).expect("a font"));
    let mut doc = Document::new(fonts);
    let body = doc.body();
    let code = element(&mut doc, body, "div", "code");
    let span = element(&mut doc, code, "span", "");
    text(&mut doc, span, "let x = 1;");
    let p = element(&mut doc, body, "p", "");
    text(&mut doc, p, "words");
    doc.add_stylesheet("app.css", ".code { font-family: monospace; }")
        .expect("parses");
    doc
}

#[test]
fn monospace_the_bundle_does_not_bind_is_refused_once_naming_where_it_is_declared() {
    // Given
    let mut doc = without_monospace();

    // When
    let errors = doc.update(viewport(400.0, 100.0)).err().expect("refused");

    // Then: the div that declares it, not the span inheriting it
    let refused: Vec<_> = (errors.iter())
        .filter_map(|e| match e {
            ElementError::Unhonoured {
                element,
                property,
                value,
                declared,
                ..
            } => Some((
                element.as_str(),
                *property,
                value.as_str(),
                declared.as_deref(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        refused,
        [(
            "<div class=\"code\">",
            "font-family",
            "monospace",
            Some("app.css:1:9")
        )],
        "{errors:?}"
    );
}

#[test]
fn a_bundle_without_monospace_lays_out_sans_serif() {
    // Given: the same page, the div in sans-serif
    let mut doc = without_monospace();
    doc.add_stylesheet("more.css", ".code { font-family: sans-serif; }")
        .expect("parses");

    // When / Then
    doc.update(viewport(400.0, 100.0)).expect("updates");
}
