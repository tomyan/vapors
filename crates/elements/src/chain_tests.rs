//! `Document::each_in_chain`: a node and its ancestors, the node first,
//! as `chain` lists them.

use vapors_dom::Dom;
use vapors_text::FontSystem;

use crate::document::Document;

#[test]
fn a_node_and_its_ancestors_are_walked_node_first_up_to_the_root() {
    // Given: body > outer > inner > leaf, and a node under no parent
    let mut doc = Document::new(FontSystem::bundle_only());
    let [outer, inner, leaf, alone] = [(); 4].map(|()| doc.create_element("div"));
    let body = doc.body();
    doc.append(body, outer);
    doc.append(outer, inner);
    doc.append(inner, leaf);

    for node in [leaf, inner, outer, body, doc.root(), alone] {
        // When
        let walked: Vec<_> = doc.each_in_chain(node).collect();

        // Then
        assert_eq!(walked, doc.chain(node), "{node:?}");
        assert_eq!(walked[0], node);
    }
    let walked: Vec<_> = doc.each_in_chain(leaf).collect();
    assert_eq!(walked, [leaf, inner, outer, body, doc.root()]);
    assert_eq!(doc.each_in_chain(alone).count(), 1);
}
