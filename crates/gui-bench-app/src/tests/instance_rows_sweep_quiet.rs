//! Node-free order rows (the proof mode): an update with nothing to do
//! still drops the kept template styles whose last holder has gone,
//! after a reclaim dropped held rows (which notes nothing) and after
//! rows removed with nothing held. A release build takes the quiet
//! update's shortcut here, so an update there that skips its sweep of
//! the shared styles must still do this; a debug build runs the full
//! update, which always sweeps.
use super::instance_rows_order::{order_rows, other_template_inputs};
use crate::app::{Mounted, mount_node_free};
use crate::headless::refresh;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a quiet update may skip the shared styles' sweep (crates/elements/src/update_quiet.rs, \
    crates/elements/src/style/share.rs) only when the last sweep dropped nothing and neither an update with \
    work nor a reclaim has run since; reproduce: cargo nextest run --release -p vapors-gui-bench-app \
    --features e712-node-free instance_rows_sweep_quiet";

const ROWS: usize = 40;

/// An entry holds its parent's style, so a row's styles go one template
/// level a sweep; more updates than an order row's template is deep.
const SWEEPS: usize = 8;

/// The kept template entries beyond those the sidebar's regions hold.
fn entries(mounted: &Mounted) -> usize {
    let doc = mounted.document.borrow();
    doc.node_free_template_entries() - other_template_inputs(&doc)
}

/// The rows mounted and styled, freed nodes held or not, then every row
/// removed by a search no row matches, and the update that removes them.
fn rows_removed(hold: bool) -> Mounted {
    let mounted = mount_node_free(ROWS);
    mounted.document.borrow_mut().hold_freed(hold);
    refresh(&mounted);
    assert!(
        entries(&mounted) > 0,
        "no entry kept: nothing is tested\n{FIX}"
    );
    mounted.search.set("z".into());
    refresh(&mounted);
    assert_eq!(
        order_rows(&mounted.document.borrow()),
        0,
        "z left rows\n{FIX}"
    );
    mounted
}

/// [`SWEEPS`] updates with nothing noted before them. In a release
/// build each must be the shortcut, which asks no layout.
fn quiet_updates(mounted: &Mounted) {
    for update in 0..SWEEPS {
        refresh(mounted);
        let asked = mounted.document.borrow().update_counts().layout_calls;
        assert!(
            cfg!(debug_assertions) || asked == 0,
            "update {update} asked {asked} layouts: it was not quiet, so the quiet sweep is not tested\n{FIX}"
        );
    }
}

#[test]
fn quiet_updates_after_a_reclaim_drop_the_template_styles_the_held_rows_kept() {
    // Given: every row removed and held
    let mounted = rows_removed(true);
    // quiet updates first, so the update with work before them owes no
    // sweep and only the reclaim can make the next ones sweep
    quiet_updates(&mounted);
    assert!(
        entries(&mounted) > 0,
        "the held rows keep their styles until the reclaim\n{FIX}"
    );

    // When: the reclaim drops them, noting nothing, and quiet updates run
    let _ = vapors_signals::reclaim(usize::MAX);
    while mounted.document.borrow_mut().reclaim(usize::MAX) {}
    quiet_updates(&mounted);

    // Then
    assert_eq!(
        entries(&mounted),
        0,
        "entries kept with no row to hold them\n{FIX}"
    );
}

#[test]
fn quiet_updates_after_rows_were_removed_drop_their_template_styles() {
    // Given: every row removed with nothing held; the removing update
    // swept before its layout and paint let go of the rows' records
    let mounted = rows_removed(false);

    // When
    quiet_updates(&mounted);

    // Then
    assert_eq!(
        entries(&mounted),
        0,
        "entries kept with no row to hold them\n{FIX}"
    );
}

#[test]
fn quiet_updates_with_every_row_shown_keep_its_template_styles() {
    // Given
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    let kept = entries(&mounted);
    assert!(kept > 0, "no entry kept: nothing is tested\n{FIX}");

    // When
    quiet_updates(&mounted);

    // Then
    assert_eq!(entries(&mounted), kept, "{FIX}");
}
