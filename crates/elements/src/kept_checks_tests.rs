//! The listener marks the style phase checks again are sized by the
//! last edit, not by the page (docs/plans/perf-finish-line.md,
//! property 1); and a node that leaves the tree is dropped from every
//! kept set, whichever hold it.

use std::collections::HashSet;

use vapors_dom::NodeId;

use super::KeptChecks;
use crate::test_rows::{ROWS, mounted};

#[test]
fn the_listener_marks_of_a_mount_are_not_kept_at_its_capacity() {
    // Given: every row gets a listener before the mount
    // When: the mount's update runs (in `mounted`)
    let (doc, _) = mounted(true);

    // Then: the marks `touched` iterates on the next update are empty, at no capacity
    let marked = &doc.checks.marked;
    assert!(marked.is_empty(), "{marked:?}");
    assert!(
        marked.capacity() < ROWS / 10,
        "the listener marks have capacity {} after mounting {ROWS} listened rows: they keep the mount's, and iterating them is O(rows) per update (kept_checks.rs, KeptChecks::checked)",
        marked.capacity()
    );
}

/// Every kept set, named.
fn sets(checks: &mut KeptChecks) -> [(&'static str, &mut HashSet<NodeId>); 4] {
    [
        ("marked", &mut checks.marked),
        ("tree", &mut checks.tree),
        ("style_attribute", &mut checks.style_attribute),
        ("styled", &mut checks.styled),
    ]
}

#[test]
fn forgetting_a_node_drops_it_from_every_set_and_keeps_the_others_there() {
    // Given: two nodes in every set
    let (gone, stays) = (NodeId(7), NodeId(9));
    let mut checks = KeptChecks::default();
    for (_, set) in sets(&mut checks) {
        set.extend([gone, stays]);
    }

    // When
    checks.forget(gone);

    // Then
    for (name, set) in sets(&mut checks) {
        assert!(
            !set.contains(&gone),
            "{name} still holds the forgotten node"
        );
        assert!(
            set.contains(&stays),
            "{name} lost a node that was not forgotten"
        );
    }
}

#[test]
fn forgetting_a_node_only_one_set_holds_drops_it_there() {
    for held in 0..4 {
        // Given: one set holds the node, the others nothing
        let gone = NodeId(7);
        let mut checks = KeptChecks::default();
        let (name, set) = sets(&mut checks).into_iter().nth(held).expect("four sets");
        set.insert(gone);

        // When
        checks.forget(gone);

        // Then
        for (_, set) in sets(&mut checks) {
            assert!(
                set.is_empty(),
                "{name} alone held the node and something still does"
            );
        }
    }
}
