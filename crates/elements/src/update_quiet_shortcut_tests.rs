//! The quiet update's shortcut (`update_quiet.rs` `keep_quiet`), which
//! release builds take: a document updated by it ends as its twin
//! updated by the full update does, but for the layout asks, none. Debug
//! builds run the full update, so these tests force the shortcut on one
//! twin.

use vapors_dom::NodeId;

use super::forcing_the_shortcut;
use super::shortcut_pages::{page_after_a_reclaim, page_hiding_text, page_with_frames_and_shapes};
use super::tests::{VIEWPORT, page};
use crate::UpdateCounts;
use crate::document::Document;

/// What an update leaves that the next frame, the next update or a
/// test reads.
#[derive(Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts an update leaves, compared whole; not a state"
)]
struct After {
    revision_kept: bool,
    counts: UpdateCounts,
    noted: bool,
    settle_due: bool,
    texts_kept: (usize, usize),
    text_bytes: usize,
    unheld_text_bytes: usize,
    hovered: Option<NodeId>,
    frames_worked: usize,
    hits_known_unchanged: bool,
    laid_out_recorded: usize,
    shared_styles: (usize, usize),
}

/// Updates `doc`, settled before, and reads what the update left.
fn update_and_read(doc: &mut Document) -> After {
    let before = doc.painted().map(crate::painted::Painted::revision);
    doc.settle.due = false;
    doc.update(VIEWPORT).expect("updates");
    let painted = doc.painted().expect("painted");
    let revision = painted.revision();
    let (frames_worked, hits) = (painted.frames_worked, &painted.hits_changed);
    let hits_known_unchanged = *hits == crate::kept_hits::HitsChanged::Known(Vec::new());
    After {
        revision_kept: before == Some(revision),
        counts: doc.update_counts(),
        noted: doc.changed_since_update(),
        settle_due: doc.settle.due,
        texts_kept: doc.texts.kept_counts(),
        text_bytes: doc.texts.kept_bytes(),
        unheld_text_bytes: doc.texts.unheld_bytes(),
        hovered: doc.pointer.hovered,
        frames_worked,
        hits_known_unchanged,
        laid_out_recorded: doc.boxes.last_laid_out.len(),
        shared_styles: shared_styles(doc),
    }
}

/// The shared computed and used styles `doc` keeps.
fn shared_styles(doc: &Document) -> (usize, usize) {
    let kept = doc.kept.as_ref().expect("styled");
    kept.shared.kept_counts()
}

/// One quiet update of each twin, `full` by the full update and
/// `short` by the shortcut; panics, naming `step`, unless both end
/// alike and only the shortcut asked no layout.
fn update_both(full: &mut Document, short: &mut Document, step: &str) {
    assert!(full.quiet(VIEWPORT).is_some(), "{step}: full twin quiet");
    assert!(short.quiet(VIEWPORT).is_some(), "{step}: short twin quiet");
    let mut by_full = update_and_read(full);
    let by_short = forcing_the_shortcut(|| update_and_read(short));
    assert!(by_full.counts.layout_calls > 0, "{step}: full update asks");
    assert_eq!(by_short.counts.layout_calls, 0, "{step}: shortcut taken");
    by_full.counts.layout_calls = 0;
    assert_eq!(by_short, by_full, "{step}");
}

#[test]
fn a_quiet_update_by_the_shortcut_ends_as_the_full_update_does() {
    // Given
    let ((mut full, _), (mut short, _)) = (page(), page());

    // When / Then
    update_both(&mut full, &mut short, "the first quiet update");
}

#[test]
fn quiet_updates_by_the_shortcut_age_and_trim_unshown_text_as_full_updates_do() {
    // Given: text no paint shows, which the cache ages a quiet update
    // at a time and trims after its grace (`text_budget.rs`)
    let (mut full, mut short) = (page_hiding_text(60), page_hiding_text(60));
    let unheld = full.texts.unheld_bytes();
    assert!(unheld > 0, "unshown text is kept");

    // When / Then: each of ten quiet updates, past the grace
    for step in 0..10 {
        update_both(&mut full, &mut short, &format!("quiet update {step}"));
    }
    assert!(
        short.texts.unheld_bytes() < unheld,
        "the unshown text was trimmed"
    );
}

#[test]
fn a_quiet_update_by_the_shortcut_with_a_resting_pointer_ends_as_the_full_update_does() {
    // Given: the pointer resting on the row, which it hovers. Neither
    // update tests the hover: the kept paint's hits are unchanged, and a
    // scene's hits move only with a noted change (`scene_hits.rs`)
    let rest = |(mut doc, row): (Document, NodeId)| {
        doc.pointer.position = Some([5.0, 5.0]);
        doc.pointer.hovered = Some(row);
        doc
    };
    let (mut full, mut short) = (rest(page()), rest(page()));

    // When / Then
    update_both(&mut full, &mut short, "the quiet update under the pointer");
}

#[test]
fn the_paint_a_quiet_update_by_the_shortcut_keeps_answers_reads_as_the_full_updates_does() {
    // Given: twins, one updated quietly by the shortcut
    let ((mut full, row), (mut short, short_row)) = (page(), page());
    full.update(VIEWPORT).expect("updates");
    forcing_the_shortcut(|| short.update(VIEWPORT).map(|_| ()).expect("updates"));
    assert_eq!(short.update_counts().layout_calls, 0, "shortcut taken");

    // When: the reads a frame and the app make of the paint
    let read = |doc: &Document, row: NodeId| {
        let painted = doc.painted().expect("painted");
        (
            painted.is_visible(row),
            painted.border_box(row),
            painted.hit([5.0, 5.0]) == Some(row),
        )
    };

    // Then
    assert_eq!(read(&short, short_row), read(&full, row));
    assert!(read(&short, short_row).0, "the row is visible");
}

#[test]
fn a_quiet_update_by_the_shortcut_keeps_frames_lanes_and_shapes_as_the_full_update_does() {
    // Given: a last paint that worked frames, framed a lane and holds a
    // shape, so the gauges and the kept paint's frame count are not 0
    let (mut full, mut short) = (page_with_frames_and_shapes(), page_with_frames_and_shapes());
    let counts = full.update_counts();
    assert!(
        full.painted().expect("painted").frames_worked > 0,
        "frames worked"
    );
    assert!(counts.lanes_framed > 0, "a lane framed");
    assert!(counts.shapes_live > 0, "a shape held");

    assert!(full.texts.unheld_bytes() > 0, "unshown text is kept");

    // When / Then: quiet updates past the text cache's grace
    for step in 0..6 {
        let step = format!("quiet update {step} of a page with frames and shapes");
        update_both(&mut full, &mut short, &step);
    }
}

#[test]
fn a_quiet_update_by_the_shortcut_sweeps_shared_styles_a_reclaim_released() {
    // Given: a shared style released by a reclaim, which notes nothing
    let (mut full, mut short) = (page_after_a_reclaim(), page_after_a_reclaim());
    let before = shared_styles(&full);

    // When / Then: both sweep it
    update_both(&mut full, &mut short, "the quiet update after a reclaim");
    let after = shared_styles(&short);
    assert!(after.0 < before.0, "swept: {before:?} then {after:?}");
}
