//! The template style table drops an entry once the last holder of its
//! styles has gone, at the first quiet update after: after a reclaim
//! dropped held rows, and after rows removed without holding. A quiet
//! update that skips its sweep must still do this.

use vapors_dom::Dom;

use vapors_dom::instance::RecordBuilder;

use super::shared_page::{Member, rows, template};
use super::test_page::viewport;
use crate::document::Document;
use crate::update::forcing_the_shortcut;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a quiet update may skip Shared::sweep only when the last sweep dropped nothing and no holder \
    of a style has been released since (a non-quiet update, a reclaim); reproduce: cargo nextest run \
    -p vapors-elements --features e712-diag instance::sweep_tests";

const CSS: &str = ".row { position: relative; height: 20px; } \
    .a { width: 10px; height: 10px; } .cell { width: 10px; height: 10px; background-color: rgb(1 2 3); }";

/// Three node-free rows of `.a` and `.cell`, of equal inputs, whose keys
/// carry compiled winners so their members' styles are kept by inputs
/// (`instance_shared_page.rs`); not yet updated.
fn page() -> (Document, Vec<vapors_dom::NodeId>) {
    let member = |class| Member {
        class,
        toggle: None,
        width: false,
    };
    let records = [(); 3].map(|()| RecordBuilder::new(0, 0).finish());
    rows(
        template(CSS, &[member("a"), member("cell")]),
        (CSS, ""),
        &records,
    )
}

/// The sweeps of `doc`'s shared styles so far.
fn sweeps(doc: &Document) -> usize {
    doc.kept.as_ref().expect("styled").shared.sweeps
}

/// The template styles `doc` keeps.
fn kept_templates(doc: &Document) -> usize {
    let kept = doc.kept.as_ref().expect("styled");
    kept.shared.templates.len()
}

/// A page of compact rows, updated, every row then removed and the page
/// updated again; freed nodes held when `hold`.
fn rows_removed(hold: bool) -> Document {
    let (mut doc, roots) = page();
    doc.hold_freed(hold);
    doc.update(viewport()).expect("updates");
    assert!(
        kept_templates(&doc) > 0,
        "the rows' member style is kept, or nothing is tested"
    );
    for root in roots {
        doc.remove(root);
    }
    doc.update(viewport()).expect("updates");
    doc
}

/// Quiet updates until one sweeps nothing more, so the next quiet update
/// sweeps only if something released a holder since: the update with
/// work before them owes one sweep.
fn settle(doc: &mut Document) {
    quiet_update(doc);
    quiet_update(doc);
    let settled = sweeps(doc);
    quiet_update(doc);
    assert_eq!(
        sweeps(doc),
        settled,
        "settled: a quiet update sweeps no more\n{FIX}"
    );
}

/// One update that must be quiet, by the shortcut.
fn quiet_update(doc: &mut Document) {
    assert!(
        doc.quiet(viewport()).is_some(),
        "nothing was noted: the update is quiet"
    );
    forcing_the_shortcut(|| doc.update(viewport()).map(|_| ()).expect("updates"));
}

#[test]
fn a_quiet_update_after_a_reclaim_drops_the_template_styles_the_held_rows_kept() {
    // Given: every compact row removed and held, the update after it run
    let mut doc = rows_removed(true);
    assert!(
        kept_templates(&doc) > 0,
        "the held rows still hold their styles"
    );

    settle(&mut doc);

    // When: the held rows are dropped, which notes nothing, and a quiet update runs
    let _ = doc.reclaim(usize::MAX);
    quiet_update(&mut doc);

    // Then
    assert_eq!(kept_templates(&doc), 0, "{FIX}");
}

#[test]
fn a_quiet_update_after_rows_were_removed_drops_their_template_styles() {
    // Given: every compact row removed with nothing held, the update after it run
    let mut doc = rows_removed(false);

    // When
    quiet_update(&mut doc);

    // Then
    assert_eq!(kept_templates(&doc), 0, "{FIX}");
}

#[test]
fn quiet_updates_with_nothing_released_keep_the_template_styles_live_rows_hold() {
    // Given: compact rows, updated
    let (mut doc, _roots) = page();
    doc.update(viewport()).expect("updates");
    let kept = kept_templates(&doc);
    assert!(
        kept > 0,
        "the rows' member style is kept, or nothing is tested"
    );

    // When: two quiet updates
    quiet_update(&mut doc);
    quiet_update(&mut doc);

    // Then
    assert_eq!(kept_templates(&doc), kept, "{FIX}");
}

#[test]
fn a_second_quiet_update_with_nothing_released_does_not_sweep() {
    // Given: compact rows, updated, then one quiet update, whose sweep
    // drops nothing
    let (mut doc, _roots) = page();
    doc.update(viewport()).expect("updates");
    quiet_update(&mut doc);
    let before = sweeps(&doc);

    // When
    quiet_update(&mut doc);

    // Then
    assert_eq!(sweeps(&doc), before, "{FIX}");
}

#[test]
fn a_quiet_update_after_holding_is_turned_off_drops_the_template_styles_the_held_rows_kept() {
    // Given: every compact row removed and held, the table settled
    let mut doc = rows_removed(true);
    settle(&mut doc);
    assert!(
        kept_templates(&doc) > 0,
        "the held rows still hold their styles"
    );

    // When: holding is turned off, which drops what is held and notes nothing
    doc.hold_freed(false);
    quiet_update(&mut doc);

    // Then
    assert_eq!(kept_templates(&doc), 0, "{FIX}");
}

#[test]
fn a_quiet_update_after_a_sweep_that_dropped_entries_sweeps_again() {
    // Given: every compact row removed with nothing held, then one quiet
    // update, whose sweep drops the rows' entries. An entry pins its
    // parent's styles, and one pass visits entries in the order of their
    // Rc addresses, so the table may empty in that pass or in the next:
    // neither is asserted
    let mut doc = rows_removed(false);
    quiet_update(&mut doc);
    let before = sweeps(&doc);

    // When
    quiet_update(&mut doc);

    // Then: the dropping sweep left the table unsettled, so this update
    // swept, and nothing the removed rows pinned is left
    let shared = &doc.kept.as_ref().expect("styled").shared;
    assert_eq!(
        (
            sweeps(&doc) - before,
            shared.kept_counts(),
            shared.templates.len()
        ),
        (1, (0, 0), 0),
        "{FIX}"
    );
}

#[path = "instance_sweep_skip_tests.rs"]
mod skip_tests;
