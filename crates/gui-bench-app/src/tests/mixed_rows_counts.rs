//! Which regions of a mixed row stay compact, counted on a run
//! (`Document::compact_counts`): with no dynamic child the whole row is
//! one compact region; beside one or many dynamic children each cell
//! holding elements is a compact region of its own, at every cell
//! count, and stays so while the dynamic children toggle and change.

use vapors_elements::CompactCounts;

use super::mixed_support::{KINDS, Kind, MixedPage};

const FIX: &str = "a mixed row's cells no longer mount compact beside its dynamic children \
                   (compiler codegen/instance_subtrees.rs, instance_subtree_emit.rs); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app mixed_rows_counts";

const ROWS: usize = 6;

/// The compact regions one row of `kind` mounts: the row itself with no
/// dynamic child, else each of its cells.
fn regions_per_row(kind: Kind) -> usize {
    if kind.dynamic == 0 { 1 } else { kind.cells }
}

/// `regions` compact regions mounted and live, none refused.
fn all_compact(regions: usize) -> CompactCounts {
    CompactCounts {
        instances: regions,
        mounted: regions,
        live: regions,
        ..CompactCounts::default()
    }
}

#[test]
fn each_cell_beside_dynamic_children_mounts_as_a_compact_region() {
    for kind in KINDS {
        // Given, When
        let page = MixedPage::mount(kind, ROWS, true);

        // Then
        let counts = page.dom.borrow().compact_counts();
        let wanted = all_compact(ROWS * regions_per_row(kind));
        assert_eq!(counts, wanted, "{kind:?}\n{FIX}");
    }
}

#[test]
fn the_ordinary_control_mounts_no_compact_region() {
    for kind in KINDS {
        // Given, When
        let page = MixedPage::mount(kind, ROWS, false);

        // Then
        let counts = page.dom.borrow().compact_counts();
        assert_eq!(counts.live, 0, "{kind:?}\n{FIX}");
    }
}

#[test]
fn compact_cells_build_fewer_boxes_than_the_ordinary_control() {
    for kind in KINDS {
        // Given, When
        let (ours, control) = (
            MixedPage::mount(kind, ROWS, true),
            MixedPage::mount(kind, ROWS, false),
        );

        // Then: a compact region's members are held by its instance
        let built = |page: &MixedPage| page.dom.borrow().update_counts().boxes_built;
        let (few, many) = (built(&ours), built(&control));
        assert!(
            few < many,
            "{kind:?}: {few} boxes, the control {many}\n{FIX}"
        );
    }
}

#[test]
fn the_cells_stay_compact_while_the_dynamic_children_toggle_and_change() {
    for kind in KINDS.into_iter().filter(|kind| kind.dynamic > 0) {
        // Given
        let page = MixedPage::mount(kind, ROWS, true);

        // When: the block hidden and shown, its label edited
        page.controls.shown.set(false);
        page.layout();
        page.controls.shown.set(true);
        page.controls.label.set("again".to_owned());
        page.layout();

        // Then
        let counts = page.dom.borrow().compact_counts();
        let wanted = all_compact(ROWS * regions_per_row(kind));
        assert_eq!(counts, wanted, "{kind:?}\n{FIX}");
    }
}
