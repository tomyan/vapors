//! An update with nothing to do: nothing was noted since the last
//! successful update (`Changes::since_update`, set by every write the
//! next update reads, `update.rs` `note_change`), it is asked for the
//! same viewport, and no work is owed (no node to check, box marked or
//! style dirty, and boxes kept to build on). Such an update builds,
//! lays out and paints nothing new and keeps the last paint whole, so it
//! keeps that paint's revision.
//!
//! What it does not read, and so does not test: the device's longest
//! image side (`Document::set_max_image_side`), which only images
//! registered later are checked against (`images.rs` `register`); the
//! `scroll` and `resize` events owed, which `update_frame.rs` fires
//! around the update from offsets and sizes the update leaves as they
//! were.
//!
//! A debug build holds every such update to that (`assert_did_nothing`):
//! a write that changes what an update shows without noting it fails
//! there, in whichever test makes it.

use crate::UpdateCounts;
use crate::document::Document;
use crate::painted::Painted;
use crate::update::Viewport;

impl Document {
    /// The last paint's revision when an update for `viewport` now has
    /// nothing to do; `None` when there is no paint (a new document, or
    /// one whose last update was refused), a change was noted since, or
    /// the viewport differs from the one the last paint was made for, or
    /// work is owed (`owes_work`).
    pub(crate) fn quiet(&self, viewport: Viewport) -> Option<u64> {
        let painted = self.painted.as_ref()?;
        let changes = self.changes;
        let still = !changes.since_update && changes.shown_for == Some(viewport);
        (still && !self.owes_work()).then(|| painted.revision())
    }

    /// Whether the next update owes work whatever was noted: nodes to
    /// check again (`listen` and `declare_events` mark them, and change
    /// only what is refused, so they note nothing), boxes marked, styles
    /// dirty, or no boxes kept to build on.
    fn owes_work(&self) -> bool {
        !self.checks.none_owed()
            || !self.boxes.marks.is_empty()
            || !self.dirty.is_empty()
            || !self.boxes.holds_boxes()
    }
}

/// The counts an update that did nothing reports: the gauges of what is
/// held (`styles_live`, `shapes_live`, `shape_slots`, and the lanes
/// kept framed, `lanes_framed`), the layout asks answered from caches
/// (`layout_calls`; none laid out), and the hover test
/// owed when a watched scene's hits moved while the pointer was away
/// (`events_hit.rs` `rehover_in`), which changes nothing shown.
fn as_quiet(counts: &UpdateCounts) -> UpdateCounts {
    UpdateCounts {
        styles_live: counts.styles_live,
        shapes_live: counts.shapes_live,
        shape_slots: counts.shape_slots,
        lanes_framed: counts.lanes_framed,
        layout_calls: counts.layout_calls,
        hovers_tested: counts.hovers_tested,
        ..UpdateCounts::default()
    }
}

/// Panics, naming what differs, unless an update that started quiet at
/// `revision` kept the last paint whole and did no work.
pub(crate) fn assert_did_nothing(revision: u64, counts: &UpdateCounts, painted: &Painted) {
    assert_eq!(
        (painted.revision(), *counts),
        (revision, as_quiet(counts)),
        "an update with nothing noted since the last did work or painted anew: a write changed \
         what the update reads without `note_change` (update.rs), or the viewport test misses \
         an input (update_quiet.rs); the counts left of each pair are this update's; reproduce \
         with the failing test, or cargo nextest run -p vapors-elements update::quiet"
    );
}

#[cfg(test)]
#[path = "update_quiet_tests.rs"]
mod tests;
