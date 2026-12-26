//! What the quiet update's shortcut (`update_quiet.rs` `keep_quiet`)
//! leaves in region state. Each test forces the shortcut, so the state is
//! held on the shortcut itself and not on a debug full update.

use super::marks_walk_tests::{changed, pages, retext};
use super::review_tests::{FAR_VIEW, far_rows};
use super::selection_tests::{VIEWPORT, update};
use crate::document::Document;
use crate::layout::region::build::production_selection;
use crate::layout::region::nested::NestedCounts;
use crate::update::forcing_the_shortcut;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the shortcut resets the region counts a layout left (`region_counted`) and the members \
    drawn, and returns before `release_regions` (update.rs update, update_quiet.rs keep_quiet); reproduce: \
    cargo nextest run -p vapors-elements layout::region::quiet_tests";

#[test]
fn a_quiet_update_by_the_shortcut_reports_no_region_work() {
    // Given: a row standing, and an update whose evaluator counted work
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[1], "a label, changed");
    });
    let on = &mut pages[1].0;
    assert!(on.boxes.region_counted, "the edit's evaluator counted");
    assert!(on.quiet(VIEWPORT).is_some(), "nothing to do");

    // When: a quiet update by the shortcut
    forcing_the_shortcut(|| update(on));

    // Then: the last update's region counts are not left standing
    assert_eq!(on.update_counts().layout_calls, 0, "shortcut not taken");
    assert_eq!(on.boxes.region_counts, NestedCounts::default(), "{FIX}");
    assert!(!on.boxes.region_counted, "{FIX}");
}

#[test]
fn a_quiet_update_by_the_shortcut_reports_no_members_drawn() {
    // Given: the far rows, whose last update drew members of the new
    // rows near the view
    let _production = production_selection();
    let (mut on, _) = far_rows(false);
    let drawn = on.painted().expect("painted").members_drawn;
    assert!(drawn > 0, "the last update drew no member");

    // When
    forcing_the_shortcut(|| on.update(FAR_VIEW).map(|_| ()).expect("updates"));

    // Then
    assert_eq!(on.update_counts().layout_calls, 0, "shortcut not taken");
    let drawn = on.painted().expect("painted").members_drawn;
    assert_eq!(drawn, 0, "{FIX}");
}

#[test]
fn a_quiet_update_by_the_full_path_reports_no_members_drawn() {
    // Given: the far rows, whose last update drew members
    let _production = production_selection();
    let (mut on, _) = far_rows(false);
    let drawn = on.painted().expect("painted").members_drawn;
    assert!(drawn > 0, "the last update drew no member");

    // When: a quiet update, not forced: debug builds run the full
    // update, which keeps the last paint (`kept_paint.rs` `keep`)
    on.update(FAR_VIEW).map(|_| ()).expect("updates");

    // Then: as the shortcut leaves it
    if cfg!(debug_assertions) {
        assert!(on.update_counts().layout_calls > 0, "shortcut taken");
    }
    let drawn = on.painted().expect("painted").members_drawn;
    assert_eq!(drawn, 0, "kept_paint.rs keep; {FIX}");
}

#[test]
fn a_member_of_an_unpainted_row_is_visible_after_a_quiet_update_by_the_shortcut() {
    // Given: the last new row, left unpainted, regions off and on
    let _production = production_selection();
    let ((off, _), (mut on, roots)) = (far_rows(true), far_rows(false));
    let root = *roots.last().expect("rows shown");
    let label = on.children(root)[0];

    // When: a quiet update by the shortcut; a paint whose regions were
    // released reads no member (`painted_members.rs` panics)
    forcing_the_shortcut(|| on.update(FAR_VIEW).map(|_| ()).expect("updates"));

    // Then
    let read = |doc: &Document| {
        let painted = doc.painted().expect("painted");
        (painted.is_visible(label), painted.border_box(label))
    };
    assert_eq!(on.update_counts().layout_calls, 0, "shortcut not taken");
    assert_eq!(read(&on), read(&off), "{FIX}");
}
