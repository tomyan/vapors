//! A wheel or touch over a row removed since the last update asks for
//! the scroll target before the next update (E712 pre-PR review X1): the
//! painted scene still names the removed row, and the answer is the one
//! that scene gives, as before E712, never a panic on the stale id.
use crate::app::mount_with;
use crate::headless::{centre_of, refresh};

const FIX: &str = "see crates/elements/src/scrolling.rs scroll_target (a stale hit is read from the painted scene, not resolved); reproduce: cargo nextest run -p vapors-gui-bench-app stale_scroll_target";

#[test]
fn the_scroll_target_over_a_row_removed_since_the_last_update_is_the_painted_ones() {
    // Given: rows painted, the pointer over one, and its scroll target
    let mounted = mount_with(40, true);
    refresh(&mounted);
    let point = centre_of(&mounted, "order-row", 0);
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
