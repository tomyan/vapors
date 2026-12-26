//! Removing rows from a keyed `{for}` keeps the kept rows' nodes, frees
//! the removed rows' at once, holds them while the document holds what
//! it frees, and gives their slots to the rows mounted next; each edit
//! ends equal to a full build of the same tree.

use crate::support;

use std::collections::{BTreeSet, HashMap};

use support::keyed_rows::{Page, page};
use support::narrow_list::VIEW;
use support::oracle::assert_matches_full;
use vapors_dom::NodeId;
use vapors_signals::Owner;

/// The slot of every node in the rows (an id without its generation).
fn slots(page: &Page) -> BTreeSet<u64> {
    let doc = page.doc.borrow();
    let mut stack: Vec<NodeId> = page.rows().into_iter().map(|(_, root)| root).collect();
    let mut all = BTreeSet::new();
    while let Some(node) = stack.pop() {
        all.insert(node.0 & 0xffff_ffff);
        stack.extend(doc.children(node));
    }
    all
}

#[test]
fn a_mixed_edit_keeps_the_kept_rows_nodes_and_frees_the_removed_rows_at_once() {
    // Given
    let owner = Owner::new();
    owner.set();
    let page = page((0..10).collect());
    let before: HashMap<u32, NodeId> = page.rows().into_iter().collect();

    // When: 2, 5 and 7 go, 100 and 101 come, 9 moves first
    page.items.set(vec![9, 0, 1, 100, 3, 4, 101, 6, 8]);

    // Then
    let after = page.rows();
    let keys: Vec<u32> = after.iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, vec![9, 0, 1, 100, 3, 4, 101, 6, 8]);
    for (key, node) in &after {
        if let Some(old) = before.get(key) {
            assert_eq!(node, old, "row {key} kept its node");
        }
    }
    for key in [2, 5, 7] {
        assert!(
            !page.doc.borrow().contains(before[&key]),
            "row {key}'s node is freed"
        );
    }
    page.doc.borrow_mut().update(VIEW()).expect("updates");
    assert_matches_full(&page.doc, VIEW(), "a mixed keyed edit");
}

#[test]
fn a_held_removal_holds_the_removed_rows_until_reclaimed() {
    // Given
    let owner = Owner::new();
    owner.set();
    let page = page((0..4).collect());
    page.doc.borrow_mut().hold_freed(true);

    // When: 3 rows go
    page.items.set(vec![2]);

    // Then: 30, the freed nodes and their used styles' ids together, as
    // measured before removals reused their walk lists; none after reclaim
    assert_eq!(page.doc.borrow().held_count(), 30);
    assert!(
        !page.doc.borrow_mut().reclaim(usize::MAX),
        "reclaim drops all"
    );
    assert_eq!(page.doc.borrow().held_count(), 0);
}

#[test]
fn rows_mounted_after_a_removal_take_its_slots_and_match_a_full_build() {
    // Given
    let owner = Owner::new();
    owner.set();
    let page = page((0..20).collect());
    let before = slots(&page);

    // When: all go, the next update runs, all come back
    page.items.set(Vec::new());
    page.doc.borrow_mut().update(VIEW()).expect("updates");
    page.items.set((0..20).collect());
    page.doc.borrow_mut().update(VIEW()).expect("updates");

    // Then
    assert_eq!(
        slots(&page),
        before,
        "the remount takes the slots the removal freed"
    );
    assert_matches_full(&page.doc, VIEW(), "a remount after removing every row");
}
