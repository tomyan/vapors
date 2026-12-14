//! `dirty_roots`: which marked nodes the restyle pass starts from, and
//! in what order.

use vapors_dom::Dom;
use vapors_text::FontSystem;

use crate::document::Document;

/// body > outer > inner, where `inner` was created first and so has the
/// smaller id; and `aside` under the body.
fn page() -> (Document, [vapors_dom::NodeId; 3]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let inner = doc.create_element("div");
    let outer = doc.create_element("div");
    let aside = doc.create_element("div");
    let body = doc.body();
    doc.append(body, outer);
    doc.append(outer, inner);
    doc.append(body, aside);
    doc.dirty = crate::restyle::Dirty::default();
    (doc, [inner, outer, aside])
}

#[test]
fn marked_elements_come_parents_first_whatever_their_ids() {
    // Given: an element and its parent marked, the child's id the smaller
    let (mut doc, [inner, outer, aside]) = page();
    assert!(inner.0 < outer.0);
    doc.dirty.elements = vec![inner, aside, outer, inner];

    // When
    let (roots, singles) = doc.dirty_roots();

    // Then: shallower first, then by id; each once
    assert_eq!(roots, []);
    assert_eq!(singles, [outer, aside, inner]);
}

#[test]
fn a_marked_subtree_covers_the_marked_nodes_inside_it_and_not_itself() {
    // Given: outer's subtree marked, with inner marked as a subtree and as an element
    let (mut doc, [inner, outer, aside]) = page();
    doc.dirty.roots = vec![inner, outer];
    doc.dirty.elements = vec![inner, aside, outer];

    // When
    let (roots, singles) = doc.dirty_roots();

    // Then
    assert_eq!(roots, [outer]);
    assert_eq!(singles, [aside]);
}

#[test]
fn a_marked_node_no_longer_in_the_document_is_left_out() {
    // Given
    let (mut doc, [inner, outer, aside]) = page();
    doc.remove(aside);
    doc.dirty = crate::restyle::Dirty::default();
    doc.dirty.roots = vec![aside, inner];
    doc.dirty.elements = vec![aside, outer];

    // When
    let (roots, singles) = doc.dirty_roots();

    // Then
    assert_eq!(roots, [inner]);
    assert_eq!(singles, [outer]);
}
