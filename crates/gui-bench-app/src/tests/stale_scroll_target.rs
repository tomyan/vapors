//! A wheel or touch over a row removed since the last update asks for
//! the scroll target before the next update (E712 pre-PR review X1): the
//! painted scene still names the removed row, and the answer is the one
//! that scene gives, as before E712, never a panic on the stale id.
use crate::app::{Mounted, mount_with};
use crate::headless::{centre_of, refresh};

const FIX: &str = "see crates/elements/src/scrolling.rs scroll_target (a stale hit is read from the painted scene, not resolved); reproduce: cargo nextest run -p vapors-gui-bench-app stale_scroll_target";

#[test]
fn the_scroll_target_over_a_row_removed_since_the_last_update_is_the_painted_ones() {
    painted_answer_after_removal(&mount_with(40, true));
}

/// The same over node-free rows, where the hit is a reserved id.
#[cfg(feature = "e712-node-free")]
#[test]
fn the_scroll_target_over_a_node_free_row_removed_since_the_last_update_is_the_painted_ones() {
    painted_answer_after_removal(&crate::app::mount_node_free(40));
}

/// Over `mounted`'s first row, the scroll target before an update that
/// removes every row is the one before the removal.
fn painted_answer_after_removal(mounted: &Mounted) {
    // Given: rows painted, the pointer over one, and its scroll target
    refresh(mounted);
    let point = centre_of(mounted, "order-row", 0);
    let down = [0.0, 10.0];
    let before = mounted.document.borrow().scroll_target(point, down);

    // When: the search removes every row, with no update since
    mounted.search.set("z".into());
    let after = mounted.document.borrow().scroll_target(point, down);

    // Then
    assert!(
        before.is_some(),
        "the rows sit in a scroll container\n{FIX}"
    );
    assert_eq!(after, before, "{FIX}");
}
