//! The compare switch puts a previous-period bar in before each slot's
//! current bar, or takes them all out: positioned boxes with `z-index:
//! auto` under 24 slots in one update, which the order splice puts in
//! and takes out in place of walking the page (entry 321,
//! `crates/elements/src/order_splice_layers.rs`). Before it, each click
//! walked paint order over every order row.

use super::behaviour_top::centre_of;
use super::support::*;
use crate::app::Mounted;

/// (order walks, order splices, splice decline, kept parts visited) of
/// the last update.
fn order(mounted: &Mounted) -> (usize, usize, Option<vapors_elements::SpliceDecline>, usize) {
    let counts = mounted.document.borrow().update_counts();
    (
        counts.order_walks,
        counts.order_splices,
        counts.splice_decline,
        counts.parts_visited_kept,
    )
}

#[test]
fn compare_clicks_splice_the_previous_period_bars_in_and_out() {
    // Given
    let mounted = laid_out();
    let mut seen = Vec::new();

    // When: on, off, on, off
    for _ in 0..4 {
        click(&mounted, centre_of(&mounted, "switch", 0));
        seen.push(order(&mounted));
    }

    // Then: each spliced, and no kept part of the page visited
    assert_eq!(seen, vec![(0, 1, None, 0); 4]);
}
