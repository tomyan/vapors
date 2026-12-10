use vapors_css::ast::Stylesheet;
use vapors_dom::Dom;
use vapors_text::FontSystem;

use super::SiblingKeys;
use crate::css_element::ElementRef;
use crate::document::Document;

fn keys(css: &str) -> SiblingKeys {
    let sheet: Stylesheet = vapors_css::parse(css).expect("parses");
    SiblingKeys::default().with(&sheet)
}

/// Whether `keys` reach an element `<tag id class>`.
fn reaches(keys: &SiblingKeys, tag: &str, id: Option<&str>, class: &str) -> bool {
    let mut doc = Document::new(FontSystem::bundle_only());
    let element = doc.create_element(tag);
    doc.set_attribute(element, "class", class);
    if let Some(id) = id {
        doc.set_attribute(element, "id", id);
    }
    keys.may_restyle(&ElementRef::new(&doc.arena, element))
}

#[test]
fn selectors_reaching_no_sibling_add_no_key() {
    assert_eq!(
        keys(".r .c, .r > .c:hover { color: red; }"),
        SiblingKeys::default()
    );
    assert!(!reaches(&keys(".r .c { color: red; }"), "div", None, "r c"));
}

#[test]
fn a_reaching_group_is_keyed_by_its_last_compound() {
    // Given: the group before the subject's ends in `.b`
    let keys = keys(".a + .b .c { color: red; }");

    // Then
    assert!(reaches(&keys, "div", None, "b"));
    assert!(!reaches(&keys, "div", None, "a c"));
}

#[test]
fn a_key_needs_the_tag_case_insensitively_the_id_and_every_class() {
    // Given
    let keys = keys("li#x.r.s:first-child { color: red; }");

    // Then
    assert!(reaches(&keys, "LI", Some("x"), "s r t"));
    assert!(!reaches(&keys, "div", Some("x"), "r s"));
    assert!(!reaches(&keys, "li", Some("y"), "r s"));
    assert!(!reaches(&keys, "li", Some("x"), "r"));
}

#[test]
fn compounds_with_no_tag_id_or_class_reach_every_sibling() {
    for unkeyed in [
        "*:first-child",
        ":not(.q):last-child",
        "[data-k] + [data-k]",
        ".c:is(.r + .r *)",
    ] {
        let keys = keys(&format!("{unkeyed} {{ color: red; }}"));
        assert!(reaches(&keys, "span", None, "z"), "{unkeyed}");
    }
}

#[test]
fn an_id_alone_keys_a_compound() {
    // Given
    let keys = keys("#x + #y { color: red; }");

    // Then
    assert!(reaches(&keys, "div", Some("y"), ""));
    assert!(!reaches(&keys, "div", Some("x"), ""));
}
