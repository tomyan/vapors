//! The accessibility take with no consumer attached, over compact rows:
//! it reads their members without making them ordinary, and after a
//! compact row is mounted, one is made ordinary by a write and one is
//! removed, each incremental take and the snapshot equal those of the
//! page with selection off.

use vapors_dom::{Dom, NodeId};

use super::{ROWS, TEMPLATE, VIEWPORT, built, record};
use crate::a11y_mirror_index::AxIndex;
use crate::document::Document;

const FIX: &str = "the take's index patch walks a compact row's members as a scan does (a11y_mirror_diff.rs \
    ax_index_nodes, a11y_mirror_state.rs note_freed, Document::elements_under); reproduce: \
    cargo nextest run -p vapors-elements ax_take_tests";

/// A change between two takes.
type Change = fn(&mut Document, &[NodeId]);

/// A compact row mounted after the last row.
fn mount(doc: &mut Document, rows: &[NodeId]) {
    let list = doc.parent(rows[0]).expect("the rows' list");
    let root = doc.mount_instance(&TEMPLATE, record(ROWS));
    doc.append(list, root);
}

/// A write to row 1's name, which makes that row ordinary.
fn write(doc: &mut Document, rows: &[NodeId]) {
    let name = doc.children(rows[1])[0];
    doc.set_attribute(name, "data-note", "changed");
}

/// Row 2 removed.
fn remove(doc: &mut Document, rows: &[NodeId]) {
    doc.remove(rows[2]);
}

const CHANGES: [(&str, Change); 3] = [
    ("a compact row mounted", mount),
    ("a row made ordinary by a write", write),
    ("a row removed", remove),
];

/// Panics, naming what differs, when the index the last take kept is
/// not a scan of `doc`: a member entry missing after a mount or kept
/// after a removal. The takes compared below differ only when a member
/// carries an id or a name reference, which these members do not; this
/// reads the index itself, in release builds too.
fn assert_index_scanned(doc: &Document, step: &str) {
    let kept = doc.ax.kept_index().expect("the take kept its index");
    let differing = kept.first_differing(doc, &AxIndex::of(doc));
    assert_eq!(differing, None, "{step}: the kept index is a scan; {FIX}");
}

/// The page with selection on or off; its first take, then after each
/// change an update, the take and the snapshot; and how many rows were
/// compact after each take.
fn takes(selected: bool, defer: bool) -> (Vec<String>, Vec<usize>) {
    let select: fn(&mut Document) = if selected {
        |doc| doc.select_compact(true)
    } else {
        |doc| doc.select_compact(false)
    };
    let (mut doc, rows) = built(defer, select);
    let first = doc.take_ax_update().expect("the first take");
    let (mut taken, mut compact) = (
        vec![format!("{first:?}")],
        vec![doc.compact_root_ids().len()],
    );
    for (name, change) in CHANGES {
        change(&mut doc, &rows);
        doc.update(VIEWPORT).expect("updates");
        let take = doc.take_ax_update().expect("the take");
        let snapshot = doc.ax_mirror_snapshot().expect("updated");
        assert_index_scanned(&doc, name);
        taken.push(format!("{name}: {take:?}\n{snapshot:?}"));
        compact.push(doc.compact_root_ids().len());
    }
    (taken, compact)
}

fn incremental_takes_as_with_selection_off(defer: bool) {
    // Given, When
    let (ours, compact) = takes(true, defer);
    let (theirs, _) = takes(false, defer);

    // Then: the takes left the rows compact, but the one written; and
    // each take and snapshot is as with selection off
    let case = if defer { "deferring" } else { "not deferring" };
    assert_eq!(
        compact,
        [ROWS, ROWS + 1, ROWS, ROWS - 1],
        "{case}: compact rows after each take; {FIX}"
    );
    for (step, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
        assert_eq!(ours, theirs, "{case}: take {step}; {FIX}");
    }
}

#[test]
fn takes_with_no_consumer_over_compact_rows_mounted_written_and_removed_are_as_with_selection_off()
{
    incremental_takes_as_with_selection_off(false);
    incremental_takes_as_with_selection_off(true);
}
