//! Rows mounted outside the document before an accessibility mirror
//! attaches, inserted while it is attached: each is made ordinary at the
//! insert, at any depth of the inserted subtree, so the mirror never
//! walks a compact row, and what it takes equals the page's with
//! selection off.

use vapors_dom::{Dom, NodeId};

use crate::document::Document;

use super::selected_page::{
    FIX, ROWS, empty_page, mount_detached, mount_root_only, page, viewport,
};

/// How rows join the document: `build` makes rows outside it before the
/// attach and the node to insert; `insert` puts that node in the
/// document while the mirror is attached, then may insert `later`, a
/// row mounted outside the document before the attach too.
struct Joining {
    build: fn(&mut Document) -> (NodeId, Vec<NodeId>),
    insert: fn(&mut Document, NodeId, NodeId),
}

/// Appends `top` to the body.
fn appended(doc: &mut Document, top: NodeId, _later: NodeId) {
    let body = doc.body();
    doc.append(body, top);
}

/// A detached `div` holding `count` rows mounted outside the document.
fn holding(doc: &mut Document, count: usize) -> (NodeId, Vec<NodeId>) {
    let holder = doc.create_element("div");
    let rows: Vec<NodeId> = (0..count).map(|_| mount_detached(doc)).collect();
    for &row in &rows {
        doc.append(holder, row);
    }
    (holder, rows)
}

/// The page updated, `joining` built, a mirror attached, `joining`
/// inserted, an update; every row built, and the mirror's take and
/// snapshot.
/// Also the later row when it was left outside the document.
fn inserted_while_attached(
    selected: bool,
    joining: &Joining,
) -> (Document, Vec<NodeId>, Option<NodeId>, String) {
    let (mut doc, _) = page("", selected);
    doc.update(viewport()).expect("the first update");
    let (top, mut rows) = (joining.build)(&mut doc);
    let later = mount_detached(&mut doc);
    let consumer = doc
        .ax_mirror_attach("mirror insert test")
        .expect("attaches");
    (joining.insert)(&mut doc, top, later);
    let inserted = doc.parent(later).is_some();
    if inserted {
        rows.push(later);
    }
    doc.update(viewport()).expect("the update while attached");
    let taken = doc
        .take_ax_update_by(&consumer)
        .expect("the attached consumer takes");
    let snapshot = doc.ax_mirror_snapshot().expect("updated");
    let left = (!inserted).then_some(later);
    (doc, rows, left, format!("{taken:?}\n{snapshot:?}"))
}

fn made_ordinary_at_insert(joining: &Joining, case: &str) {
    // Given, When
    let (ours, rows, left, mirrored) = inserted_while_attached(true, joining);
    let (_, _, _, theirs) = inserted_while_attached(false, joining);

    // Then: no compact row under the mirror, each built row counted as
    // made ordinary, the mirror's output as with selection off
    assert!(
        ours.compact_root_ids().is_empty(),
        "{case}: no compact row\n{FIX}"
    );
    for row in &rows {
        assert!(
            !ours.is_node_free(*row),
            "{case}: {row:?} is ordinary\n{FIX}"
        );
    }
    // and a row left outside the document stays compact: the walk covers
    // the inserted subtree alone
    if let Some(left) = left {
        assert!(
            ours.is_node_free(left),
            "{case}: the row left outside stays compact\n{FIX}"
        );
    }
    let counts = ours.compact_counts();
    assert_eq!(
        counts.materialised_by_mutation,
        ROWS + rows.len(),
        "{case}: counts\n{FIX}"
    );
    assert_eq!(
        mirrored, theirs,
        "{case}: the mirror's take and snapshot\n{FIX}"
    );
}

#[test]
fn a_row_mounted_outside_the_document_and_inserted_while_a_mirror_is_attached_is_made_ordinary() {
    let joining = Joining {
        build: |doc| {
            let row = mount_detached(doc);
            (row, vec![row])
        },
        insert: appended,
    };
    made_ordinary_at_insert(&joining, "a row");
}

#[test]
fn rows_in_a_detached_subtree_inserted_while_a_mirror_is_attached_are_made_ordinary() {
    let joining = Joining {
        build: |doc| holding(doc, 2),
        insert: appended,
    };
    made_ordinary_at_insert(&joining, "a detached subtree");
}

#[test]
fn rows_two_levels_down_in_a_detached_container_inserted_in_one_step_are_made_ordinary() {
    let joining = Joining {
        build: |doc| {
            let (holder, rows) = holding(doc, 2);
            let container = doc.create_element("div");
            doc.append(container, holder);
            (container, rows)
        },
        insert: appended,
    };
    made_ordinary_at_insert(&joining, "two levels down");
}

#[test]
fn a_row_inserted_into_a_subtree_already_in_the_document_is_made_ordinary() {
    let joining = Joining {
        build: |doc| holding(doc, 1),
        insert: |doc, holder, later| {
            appended(doc, holder, later);
            doc.append(holder, later);
        },
    };
    made_ordinary_at_insert(&joining, "into an inserted subtree");
}

#[test]
fn a_row_inserted_before_a_row_already_in_the_document_is_made_ordinary() {
    let joining = Joining {
        build: |doc| holding(doc, 1),
        insert: |doc, holder, later| {
            appended(doc, holder, later);
            let first = doc.children(holder)[0];
            doc.insert_before(holder, later, Some(first));
        },
    };
    made_ordinary_at_insert(&joining, "a keyed insert before a row");
}

/// A page with no row, a root-only row mounted outside it, a mirror
/// attached, the row appended, an update; whether the row mounted
/// compact, the page, and the mirror's take and snapshot.
fn root_only_inserted(selected: bool) -> (bool, Document, String) {
    let mut doc = empty_page("", selected);
    doc.update(viewport()).expect("the first update");
    let row = mount_root_only(&mut doc);
    let compact = doc.is_node_free(row);
    let consumer = doc
        .ax_mirror_attach("mirror insert test")
        .expect("attaches");
    let body = doc.body();
    doc.append(body, row);
    doc.update(viewport()).expect("the update while attached");
    let taken = doc
        .take_ax_update_by(&consumer)
        .expect("the attached consumer takes");
    let snapshot = doc.ax_mirror_snapshot().expect("updated");
    (compact, doc, format!("{taken:?}\n{snapshot:?}"))
}

#[test]
fn a_root_only_row_the_only_compact_row_inserted_while_a_mirror_is_attached_is_made_ordinary() {
    // Given, When: the row holds no reserved id, and no other row is
    // compact, so no reserved id exists anywhere
    let (compact, ours, mirrored) = root_only_inserted(true);
    let (_, _, theirs) = root_only_inserted(false);

    // Then
    assert!(compact, "the root-only row mounted compact\n{FIX}");
    assert!(
        ours.compact_root_ids().is_empty(),
        "no compact row under the mirror\n{FIX}"
    );
    let counts = ours.compact_counts();
    assert_eq!(
        (
            counts.instances,
            counts.mounted,
            counts.materialised_by_mutation
        ),
        (1, 1, 1),
        "counts\n{FIX}"
    );
    assert_eq!(mirrored, theirs, "the mirror's take and snapshot\n{FIX}");
}
