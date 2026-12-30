//! A keyed reorder of compact rows, deferred ones included, keeps them
//! compact (T15): moving a root moves no member, so no row is made
//! ordinary, and the moved rows' boxes and drawing equal the page's with
//! selection off.

use vapors_dom::{Dom, NodeId};

use super::defer::{drawn, scroll_to_end};
use super::{FIX, ROWS, VIEWPORT, built};
use crate::document::Document;

/// The list with rows deferred, selection on or off, after its far
/// (deferred) row moves to the front and its first row to the end in one
/// update; its rows in their first order.
fn reordered(selected: bool) -> (Document, Vec<NodeId>) {
    let compact: fn(&mut Document) = if selected {
        |doc| doc.select_compact(true)
    } else {
        |_| {}
    };
    let (mut doc, rows) = built(true, compact);
    if selected {
        assert!(
            doc.is_deferred(rows[ROWS - 1]),
            "the far row is deferred first; {FIX}"
        );
    }
    let list = doc.children(doc.children(doc.body())[0])[0];
    doc.insert_before(list, rows[ROWS - 1], Some(rows[0]));
    doc.insert_before(list, rows[0], None);
    doc.update(VIEWPORT).expect("the reorder's update");
    (doc, rows)
}

/// The border box and visibility of `row`'s root.
fn root_box(doc: &Document, row: NodeId) -> String {
    let painted = doc.painted().expect("painted");
    format!("{:?} {}", painted.border_box(row), painted.is_visible(row))
}

#[test]
fn a_keyed_reorder_of_compact_rows_deferred_ones_included_keeps_them_compact() {
    // Given, When
    let ((mut ours, rows), (mut theirs, their_rows)) = (reordered(true), reordered(false));
    let (front, end) = (ROWS - 1, 0);

    // Then: every row compact still, none made ordinary, the moved rows'
    // boxes and deferral as with selection off, the front row drawn alike
    let counts = ours.compact_counts();
    assert_eq!(
        (
            counts.live,
            counts.materialised_by_mutation,
            counts.invalidated
        ),
        (ROWS, 0, 0),
        "counts; {FIX}"
    );
    for at in [front, end] {
        assert_eq!(
            root_box(&ours, rows[at]),
            root_box(&theirs, their_rows[at]),
            "row {at}'s box; {FIX}"
        );
        assert_eq!(
            ours.is_deferred(rows[at]),
            theirs.is_deferred(their_rows[at]),
            "row {at} deferred; {FIX}"
        );
    }
    assert_eq!(
        drawn(&ours, rows[front]),
        drawn(&theirs, their_rows[front]),
        "the front row; {FIX}"
    );

    // When: both scroll to the end, where the first row now is
    scroll_to_end(&mut ours);
    scroll_to_end(&mut theirs);

    // Then
    assert_eq!(
        ours.compact_counts().live,
        ROWS,
        "compact after the scroll; {FIX}"
    );
    assert_eq!(
        drawn(&ours, rows[end]),
        drawn(&theirs, their_rows[end]),
        "the end row; {FIX}"
    );
}
