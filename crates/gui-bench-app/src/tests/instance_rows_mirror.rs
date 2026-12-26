//! The accessibility mirror over node-free rows (E712 R5, E716 review
//! T7): attaching it makes every node-free row ordinary in place, a row
//! mounted while it is attached mounts node by node, and what the
//! mirror holds, attached or not, equals the control's. These replace
//! the proof mode's P2 refusals.
use crate::app::{Mounted, mount_with};
use crate::headless::refresh;
use vapors_dom::NodeId;
use vapors_elements::{AxMirrorNode, Document};

const ROWS: usize = 4;
const FIX: &str = "see crates/elements/src/a11y_mirror_owner.rs (attaching makes node-free rows ordinary) and crates/elements/src/instance.rs (a mount while attached goes node by node); reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-node-free instance_rows_mirror";

fn both() -> (Mounted, Mounted) {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);
    (node_free, control)
}

/// `records` with each id replaced by its node's place in `elements()`,
/// so two documents' records compare.
fn by_place(doc: &Document, records: Vec<AxMirrorNode>) -> Vec<AxMirrorNode> {
    let elements = doc.elements();
    let place = |id: NodeId| {
        let at = elements.iter().position(|&node| node == id);
        NodeId(at.expect("a record names an element") as u64)
    };
    let renumber = |mut record: AxMirrorNode| {
        record.node = place(record.node);
        record.parent = record.parent.map(place);
        record
    };
    records.into_iter().map(renumber).collect()
}

fn snapshot(mounted: &Mounted) -> Vec<AxMirrorNode> {
    let doc = mounted.document.borrow();
    by_place(&doc, doc.ax_mirror_snapshot().expect("a snapshot"))
}

/// The first take of a mirror attached to `mounted` now.
fn first_take(mounted: &Mounted) -> Vec<AxMirrorNode> {
    let taker = mounted.document.borrow_mut().ax_mirror_attach("a test");
    let taker = taker.expect("no consumer attached yet");
    refresh(mounted);
    let mut doc = mounted.document.borrow_mut();
    let update = doc.take_ax_update_by(&taker).expect("a take");
    let nodes = update.expect("a first take holds every node").nodes;
    by_place(&doc, nodes)
}

#[test]
fn attaching_the_mirror_makes_every_node_free_row_ordinary_keeping_its_ids() {
    // Given
    let mounted = crate::app::mount_node_free(ROWS);
    refresh(&mounted);
    let ids = {
        let doc = mounted.document.borrow();
        doc.reserved_ids(doc.node_free_root_ids()[0])
    };

    // When
    let _taker = mounted.document.borrow_mut().ax_mirror_attach("a test");

    // Then
    let doc = mounted.document.borrow();
    assert_eq!(doc.node_free_roots(), 0, "{FIX}");
    assert_eq!(doc.reserved_slots(), 0, "{FIX}");
    assert!(ids.iter().all(|&id| doc.contains(id)), "{FIX}");
}

#[test]
fn the_mirrors_first_take_over_node_free_rows_equals_the_controls() {
    // Given
    let (node_free, control) = both();

    // When
    let (ours, theirs) = (first_take(&node_free), first_take(&control));

    // Then
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn a_row_mounted_while_the_mirror_is_attached_mounts_node_by_node() {
    // Given: every row searched away, then the mirror attached
    let (node_free, control) = both();
    let mut takers = Vec::new();
    for mounted in [&node_free, &control] {
        mounted.search.set("z".into());
        refresh(mounted);
        takers.push(mounted.document.borrow_mut().ax_mirror_attach("a test"));
    }

    // When: clearing the search mounts the rows again
    for mounted in [&node_free, &control] {
        mounted.search.set(String::new());
        refresh(mounted);
    }

    // Then
    assert_eq!(node_free.document.borrow().node_free_roots(), 0, "{FIX}");
    assert_eq!(snapshot(&node_free), snapshot(&control), "{FIX}");
}

#[test]
fn an_unattached_snapshot_over_node_free_rows_equals_the_controls() {
    // Given
    let (node_free, control) = both();

    // Then
    assert_eq!(snapshot(&node_free), snapshot(&control), "{FIX}");
}
