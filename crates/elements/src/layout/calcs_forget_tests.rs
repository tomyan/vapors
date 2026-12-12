//! An element's calcs leave the kept calcs when it leaves the tree, and
//! when it is styled again without one.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::test_rows::viewport;

/// A page with one `.calc` element (a calc width) under the body, updated.
fn page() -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet(
        "calc.css",
        ".calc { width: calc(50% + 10px); height: 10px; }",
    )
    .expect("parses");
    let element = doc.create_element("div");
    doc.set_attribute(element, "class", "calc");
    let body = doc.body();
    doc.append(body, element);
    doc.update(viewport()).expect("updates");
    (doc, element)
}

fn calcs_held(doc: &Document) -> usize {
    let kept = doc.kept.as_ref().expect("updated");
    kept.calcs.handles().len()
}

#[test]
fn a_removed_element_s_calc_leaves_the_kept_calcs() {
    // Given
    let (mut doc, element) = page();
    assert_eq!(calcs_held(&doc), 1, "the page's one calc is kept");

    // When
    doc.remove(element);

    // Then
    assert_eq!(calcs_held(&doc), 0);
    doc.update(viewport()).expect("updates without the element");
}

#[test]
fn an_element_restyled_without_its_calc_leaves_the_kept_calcs() {
    // Given
    let (mut doc, element) = page();

    // When
    doc.set_attribute(element, "class", "plain");
    doc.update(viewport()).expect("updates");

    // Then
    assert_eq!(calcs_held(&doc), 0);
}
