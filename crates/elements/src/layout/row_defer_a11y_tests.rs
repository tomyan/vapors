//! The accessibility tree and mirror of a page with deferred rows.

use super::*;

/// A row whose first cell is a button by its role.
fn role_row(doc: &mut Document, list: NodeId, index: usize) -> NodeId {
    let row = row(doc, list, index);
    let cell = doc.children(row)[0];
    doc.set_attribute(cell, "role", "button");
    row
}

#[test]
fn rows_holding_an_element_with_a_role_are_built_in_full_and_the_tree_is_the_full_builds() {
    // Given
    let (full, skip) = (page_of(false, CSS, role_row), page_of(true, CSS, role_row));

    // When: read with no consumer attached
    let trees = (full.doc.borrow().ax_tree(), skip.doc.borrow().ax_tree());

    // Then
    let elements = trees.0.as_ref().map(Vec::len).expect("a tree");
    assert_eq!(elements, ROWS, "{FIX}");
    assert_eq!(deferred(&skip), 0, "{FIX}");
    assert_eq!(format!("{:?}", trees.0), format!("{:?}", trees.1), "{FIX}");
}

#[test]
fn every_deferred_row_is_built_once_an_accessibility_consumer_attaches() {
    // Given
    let (full, skip) = (page(false), page(true));
    let before = deferred(&skip);

    // When
    for page in [&full, &skip] {
        let mut doc = page.doc.borrow_mut();
        // the taker has no drop: the consumer stays attached
        let _ = doc.ax_mirror_attach("row-defer").expect("attaches");
        doc.update(VIEWPORT).expect("updates");
    }

    // Then
    assert!(before > 40, "{before} rows deferred before; {FIX}");
    assert_eq!(deferred(&skip), 0, "{FIX}");
    assert_same(VIEWPORT, &full, &skip, "the consumer attached");
    let mirrors = (
        full.doc.borrow().ax_mirror_snapshot(),
        skip.doc.borrow().ax_mirror_snapshot(),
    );
    assert_eq!(
        format!("{:?}", mirrors.0),
        format!("{:?}", mirrors.1),
        "{FIX}"
    );
}
