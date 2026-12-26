//! What the quiet update's shortcut (`update_quiet.rs` `keep_quiet`)
//! leaves in region state, and what the full update leaves where it
//! keeps the last paint. A test of the shortcut forces it, so the state
//! is held on the shortcut itself and not on a debug full update; the
//! test of the full update notes a change, so no build takes the shortcut.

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
fn an_update_that_keeps_the_last_paint_reports_no_members_drawn() {
    // Given: the far rows, whose last update drew members
    let _production = production_selection();
    let (mut on, _) = far_rows(false);
    let drawn = on.painted().expect("painted").members_drawn;
    assert!(drawn > 0, "the last update drew no member");

    // When: a change is noted that changes nothing shown, so the full
    // update runs in every build and keeps the last paint
    // (`kept_paint.rs` `keep`)
    let revision = on.painted().expect("painted").revision();
    on.note_change();
    on.update(FAR_VIEW).map(|_| ()).expect("updates");

    // Then: as the shortcut leaves it
    assert!(on.update_counts().layout_calls > 0, "shortcut taken");
    let kept = on.painted().expect("painted").revision();
    assert_eq!(kept, revision, "the paint was not kept");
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

// Relaxed: the two assertions below are `debug_assert!`s, compiled out of
// release builds, so their tests run in debug test builds only. Making
// them `assert!`s would retire this; they are debug-only because both run
// on every quiet update by the shortcut.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "region counts stand with `region_counted` unset")]
fn counts_left_with_the_counted_flag_unset_fail_the_reset() {
    // Given: a page whose counts stand, the flag cleared behind them
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    let on = &mut pages[1].0;
    assert!(on.boxes.region_counts.evaluations > 0, "nothing counted");
    on.boxes.region_counted = false;

    // When / Then
    on.boxes.reset_region_counts();
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "the shortcut keeps a paint whose regions were released")]
fn the_shortcut_refuses_a_paint_whose_regions_were_released() {
    // Given: the last paint, its regions released as the full update
    // releases them before layout
    let _production = production_selection();
    let (mut on, _) = far_rows(false);
    on.painted.as_mut().expect("painted").release_regions();

    // When / Then: a quiet update by the shortcut
    forcing_the_shortcut(|| on.update(FAR_VIEW).map(|_| ()).expect("updates"));
}
