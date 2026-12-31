//! Writes after a compact row's member was queried, and documents and
//! rows that go: the row written answers as the ordinary mount does
//! after the same write, and no other row's answer moves, as the key's
//! texts are shared and never written (`keyed_texts.rs`).

use vapors_dom::{Dom, NodeId};

use super::shared_answers::{answers, elements};
use super::shared_page::{FIX, ROWS, mount, page, pages};
use crate::document::Document;

/// Asks every row of both pages (so each compact row holds its composed
/// attributes), makes `write` on row 1 of each, and holds every row of
/// the compact page, and a row mounted after, to the ordinary page's.
fn assert_written_alike(write: impl Fn(&mut Document, NodeId)) {
    // Given
    let ((mut compact, mut roots), (mut ordinary, mut controls)) = pages();
    let before: Vec<_> = roots.iter().map(|&root| answers(&compact, root)).collect();
    for &control in &controls {
        answers(&ordinary, control);
    }

    // When
    write(&mut compact, roots[1]);
    write(&mut ordinary, controls[1]);
    roots.push(mount(&mut compact, ROWS[1]));
    controls.push(mount(&mut ordinary, ROWS[1]));

    // Then
    for (at, (&root, &control)) in roots.iter().zip(&controls).enumerate() {
        assert_eq!(
            answers(&compact, root),
            answers(&ordinary, control),
            "row {at} after a write to row 1, with selection on (left) and off (right)\n{FIX}"
        );
    }
    for at in [0, 2, 3] {
        assert_eq!(
            answers(&compact, roots[at]),
            before[at],
            "a write to row 1 changed row {at}'s answers\n{FIX}"
        );
    }
    assert_eq!(
        answers(&compact, roots[4]),
        before[1],
        "a row mounted after a write to its key's row answers the write\n{FIX}"
    );
}

fn cell(doc: &Document, root: NodeId) -> NodeId {
    elements(doc, root)[1]
}

#[test]
fn set_attribute_on_a_queried_member_writes_that_row_alone() {
    assert_written_alike(|doc, root| {
        let cell = cell(doc, root);
        doc.set_attribute(cell, "role", "gridcell");
        doc.set_attribute(cell, "data-new", "1");
        assert_eq!(
            doc.attribute(cell, "role"),
            Some("gridcell"),
            "the write was not read back\n{FIX}"
        );
    });
}

#[test]
fn a_class_toggle_on_a_queried_member_writes_that_row_alone() {
    assert_written_alike(|doc, root| {
        let cell = cell(doc, root);
        doc.toggle_classes(cell, &[("hot", false), ("dim", true)]);
        assert_eq!(
            doc.attribute(cell, "class"),
            Some("cell tall dim"),
            "the toggle was not read back\n{FIX}"
        );
    });
}

#[test]
fn a_class_toggle_on_the_root_of_a_queried_row_leaves_its_members_classes() {
    assert_written_alike(|doc, root| {
        let cell = cell(doc, root);
        doc.toggle_classes(root, &[("off", true)]);
        assert_eq!(
            doc.attribute(root, "class"),
            Some("row off"),
            "the root's toggle was not read back\n{FIX}"
        );
        assert_eq!(
            doc.attribute(cell, "class"),
            Some("cell tall hot"),
            "the root's toggle reached its member's class\n{FIX}"
        );
    });
}

#[test]
fn a_style_binding_on_a_queried_member_writes_that_row_alone() {
    assert_written_alike(|doc, root| {
        let cell = cell(doc, root);
        doc.bind_style(
            cell,
            vapors_dom::BoundProperty::Width,
            vapors_dom::BoundValue::Length(77.0),
        );
        let style = doc
            .attribute(cell, "style")
            .expect("a bound cell has a style");
        assert!(
            style.contains("width: 77px"),
            "the binding was not read back: {style:?}\n{FIX}"
        );
    });
}

#[test]
fn making_a_queried_row_ordinary_keeps_every_answer() {
    assert_written_alike(|doc, root| {
        let cell = cell(doc, root);
        let before = answers(doc, root);
        doc.make_ordinary_for(cell, "the shared-text tests");
        assert!(
            !doc.is_node_free(root),
            "the row was not made ordinary\n{FIX}"
        );
        assert_eq!(
            answers(doc, root),
            before,
            "the row's nodes answer other than its composed attributes did\n{FIX}"
        );
    });
}

/// Two halves. Dropping the other document cannot move an answer: each
/// document owns its key texts (`Document::keyed_texts`), so the two
/// share no state, and that half only shows it. Removing a row can:
/// state kept for the row would have to survive its removal and reach
/// the row mounted after it.
#[test]
fn a_document_dropped_and_a_row_removed_leave_the_other_answers() {
    // Given: two documents of the same keys, every row queried
    let (mut kept, roots) = page(true);
    let (dropped, others) = page(true);
    let before: Vec<_> = roots.iter().map(|&root| answers(&kept, root)).collect();
    for &other in &others {
        answers(&dropped, other);
    }

    // When
    drop(dropped);
    kept.remove(roots[1]);

    // Then
    for at in [0, 2, 3] {
        assert_eq!(
            answers(&kept, roots[at]),
            before[at],
            "row {at} after another document went and row 1 was removed\n{FIX}"
        );
    }
    let again = mount(&mut kept, ROWS[1]);
    assert_eq!(
        answers(&kept, again),
        before[1],
        "a row mounted after its like was removed\n{FIX}"
    );
}

#[test]
fn a_key_first_asked_by_a_query_serves_the_mount_and_the_update_after() {
    // Given: the cell's and the plain member's keys are first asked by a query
    let ((mut compact, roots), (mut ordinary, controls)) = pages();
    let first = answers(&compact, roots[0]);

    // When: nodes of the keys are made, the page updates, a row is made ordinary
    let viewport = crate::update::Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    };
    compact.update(viewport).expect("the compact page lays out");
    ordinary
        .update(viewport)
        .expect("the ordinary page lays out");
    let cell = cell(&compact, roots[2]);
    compact.make_ordinary_for(cell, "the shared-text tests");

    // Then
    assert_eq!(answers(&compact, roots[0]), first, "{FIX}");
    for (at, (&root, &control)) in roots.iter().zip(&controls).enumerate() {
        assert_eq!(
            answers(&compact, root),
            answers(&ordinary, control),
            "row {at}\n{FIX}"
        );
    }
}
