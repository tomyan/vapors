//! A description of a node is text for a refusal's message
//! (`check::describe`): the checks and calls that every element of a
//! mount goes through build one only for an element they refuse.

use vapors_dom::{BoundProperty, BoundValue, Dom, NodeId, StyleKey};
use vapors_text::FontSystem;

use crate::check::{described, elements};
use crate::document::Document;
use crate::style::UsedMap;
use crate::test_rows::{mounted, viewport};

static BAR: StyleKey = StyleKey {
    site: "crates/x/bars.wisp:3:5",
    scope: Some("bars.wisp"),
    tag: "div",
    classes: &["bar"],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[BoundProperty::Height],
    winners: vapors_dom::Winners::Unanalysed,
};

/// How many descriptions `run` built.
fn descriptions<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = described();
    let result = run();
    (result, described() - before)
}

/// A document holding one `tag` element under the body, not updated.
fn one(tag: &str) -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let element = doc.create_element(tag);
    let body = doc.body();
    doc.append(body, element);
    (doc, element)
}

#[test]
fn the_media_checks_describe_no_element_of_a_page_with_nothing_to_refuse() {
    // Given: a thousand plain rows, mounted
    let (doc, _) = mounted(false);
    let all = elements(&doc.arena, doc.root());
    let used = &doc.kept.as_ref().expect("updated").used;

    // When
    let (errors, described) = descriptions(|| crate::media_checks::refusals(&doc, &all, used, 1.0));

    // Then
    assert_eq!(errors.len(), 0, "{errors:?}");
    assert_eq!(
        described, 0,
        "the media checks described elements of a page that refuses nothing: a description is built only for a refusal (check.rs, described_if_any)"
    );
}

#[test]
fn an_img_with_something_to_refuse_is_described_once_and_named_in_each_refusal() {
    // Given: an img whose src names no registered image
    let (mut doc, img) = one("img");
    doc.set_attribute(img, "src", "missing.png");

    // When
    let (errors, described) = descriptions(|| {
        crate::img_checks::refusals(&doc.images, &doc.arena, &[img], &UsedMap::default())
    });

    // Then
    assert!(!errors.is_empty(), "the img refuses");
    for error in &errors {
        let text = error.to_string();
        assert!(
            text.starts_with("<img"),
            "the refusal names its img: {text}"
        );
    }
    assert_eq!(described, 1);
}

#[test]
fn binding_a_keyed_element_s_style_describes_nothing() {
    // Given
    let mut doc = Document::new(FontSystem::bundle_only());
    let bar = doc.create_keyed_element(&BAR);
    let body = doc.body();
    doc.append(body, bar);

    // When
    let ((), described) =
        descriptions(|| doc.bind_style(bar, BoundProperty::Height, BoundValue::Length(10.0)));

    // Then
    assert_eq!(described, 0);
    assert_eq!(doc.current_attribute(bar, "style"), Some("height: 10px"));
}

#[test]
fn binding_an_element_with_no_key_is_refused_naming_it() {
    // Given
    let (mut doc, plain) = one("div");

    // When
    doc.bind_style(plain, BoundProperty::Height, BoundValue::Length(10.0));
    let errors = doc.update(viewport()).err().unwrap_or_default();

    // Then
    let texts: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(
        texts.iter().any(|text| text.contains(
            "<div> was not created by create_keyed_element, so it has no `style:` binding"
        )),
        "{texts:?}"
    );
}

#[test]
fn a_binding_that_changes_keeps_one_style_attribute_with_the_new_text() {
    // Given
    let mut doc = Document::new(FontSystem::bundle_only());
    let bar = doc.create_keyed_element(&BAR);
    doc.bind_style(bar, BoundProperty::Height, BoundValue::Length(10.0));

    // When
    doc.bind_style(bar, BoundProperty::Height, BoundValue::Length(12.0));

    // Then
    assert_eq!(doc.current_attribute(bar, "style"), Some("height: 12px"));
}
