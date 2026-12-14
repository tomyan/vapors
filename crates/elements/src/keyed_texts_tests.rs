//! What a keyed element reads as: its tag and attributes come from its
//! key, the tag borrowed from it (`node.rs`), and read through the
//! document as an element created by tag and written to; an unkeyed
//! element owns its tag's text.

use vapors_dom::{Dom, SCOPE_ATTRIBUTE, StyleKey};
use vapors_text::FontSystem;

use crate::document::Document;

static ROW: StyleKey = StyleKey {
    site: "src/texts.wisp:3:1",
    scope: Some("texts.wisp"),
    tag: "section",
    classes: &["row", "tall"],
    toggles: &["marked", "wide"],
    attributes: &[("role", "row"), ("aria-label", "A row")],
    style: Some("height: 24px"),
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

static BARE: StyleKey = StyleKey {
    site: "src/texts.wisp:9:1",
    scope: None,
    tag: "span",
    classes: &[],
    toggles: &[],
    attributes: &[],
    style: None,
    bound: &[],
    winners: vapors_dom::Winners::Unanalysed,
};

fn document() -> Document {
    Document::new(FontSystem::bundle_only())
}

#[test]
fn a_keyed_element_reads_its_tag_and_each_attribute_from_its_key() {
    // Given
    let mut doc = document();

    // When
    let row = doc.create_keyed_element(&ROW);

    // Then
    assert_eq!(doc.tag(row), Some("section"));
    let read = |name| doc.current_attribute(row, name);
    assert_eq!(read(SCOPE_ATTRIBUTE), Some("texts.wisp"));
    assert_eq!(read("class"), Some("row tall"));
    assert_eq!(read("style"), Some("height: 24px"));
    assert_eq!(read("role"), Some("row"));
    assert_eq!(read("aria-label"), Some("A row"));
    assert_eq!(read("id"), None);
}

#[test]
fn a_keyed_element_serialises_with_its_key_s_tag_and_attributes_in_name_order() {
    // Given
    let mut doc = document();
    let row = doc.create_keyed_element(&ROW);
    let bare = doc.create_keyed_element(&BARE);
    let body = doc.body();
    doc.append(body, row);
    doc.append(row, bare);

    // When
    let html = doc.inner_html(body);

    // Then
    assert_eq!(
        html,
        "<section aria-label=\"A row\" class=\"row tall\" data-wisp=\"texts.wisp\" role=\"row\" \
         style=\"height: 24px\"><span></span></section>"
    );
}

#[test]
fn a_class_directive_turned_on_adds_its_name_after_the_key_s_classes() {
    // Given
    let mut doc = document();
    let row = doc.create_keyed_element(&ROW);

    // When
    doc.toggle_classes(row, &[("wide", true)]);

    // Then
    assert_eq!(doc.current_attribute(row, "class"), Some("row tall wide"));
}

#[test]
fn an_element_created_by_tag_keeps_its_tag_after_the_text_it_was_given_is_gone() {
    // Given: a tag built at run time
    let mut doc = document();
    let tag = String::from("art") + "icle";

    // When
    let element = doc.create_element(&tag);
    drop(tag);

    // Then
    assert_eq!(doc.tag(element), Some("article"));
    let body = doc.body();
    doc.append(body, element);
    assert_eq!(doc.inner_html(body), "<article></article>");
}

#[test]
fn two_elements_of_one_key_have_their_own_attributes() {
    // Given
    let mut doc = document();
    let first = doc.create_keyed_element(&ROW);
    let second = doc.create_keyed_element(&ROW);

    // When: a directive is turned on for one
    doc.toggle_classes(first, &[("marked", true)]);

    // Then
    assert_eq!(
        doc.current_attribute(first, "class"),
        Some("row tall marked")
    );
    assert_eq!(doc.current_attribute(second, "class"), Some("row tall"));
}

fn attributes(doc: &Document, node: vapors_dom::NodeId) -> &crate::attributes::Attributes {
    &doc.arena
        .get(node, "test")
        .element()
        .expect("an element")
        .attributes
}

#[test]
fn elements_of_one_key_share_the_key_s_texts_and_a_later_one_reads_them_unchanged() {
    // Given
    let mut doc = document();
    let first = doc.create_keyed_element(&ROW);
    let second = doc.create_keyed_element(&ROW);
    for name in [SCOPE_ATTRIBUTE, "class", "style", "role", "aria-label"] {
        assert!(
            attributes(&doc, first).shares(attributes(&doc, second), name),
            "{name} is shared"
        );
    }

    // When: one is written to, then a third is made
    doc.toggle_classes(first, &[("marked", true)]);
    let third = doc.create_keyed_element(&ROW);

    // Then
    assert_eq!(
        doc.current_attribute(first, "class"),
        Some("row tall marked")
    );
    assert!(!attributes(&doc, first).shares(attributes(&doc, second), "class"));
    for node in [second, third] {
        assert_eq!(doc.current_attribute(node, "class"), Some("row tall"));
        assert_eq!(doc.current_attribute(node, "role"), Some("row"));
    }
    assert!(attributes(&doc, second).shares(attributes(&doc, third), "class"));
}

#[test]
fn an_element_takes_its_own_key_s_attributes_whichever_key_was_seen_first() {
    for order in [[&ROW, &BARE], [&BARE, &ROW]] {
        // Given
        let mut doc = document();

        // When
        let made = order.map(|key| (key.tag, doc.create_keyed_element(key)));

        // Then
        for (tag, node) in made {
            let class = (tag == "section").then_some("row tall");
            assert_eq!(doc.current_attribute(node, "class"), class, "<{tag}>");
            assert_eq!(doc.tag(node), Some(tag));
        }
    }
}
