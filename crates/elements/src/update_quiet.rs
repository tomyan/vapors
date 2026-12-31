//! An update with nothing to do: nothing was noted since the last
//! successful update (`Changes::since_update`, set by the writes the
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
//! were. Nor does it read the primary input (`set_primary_input`), which
//! `@media` reads and which marks nothing: a style it leaves stale is a
//! gap older than this check (docs/plans/resize-keeps-styles.md).
//!
//! Release builds take a shortcut on such an update (`keep_quiet`):
//! they keep the last paint and do only what the full update does on
//! it beside building, laying out and painting nothing: the text
//! cache's update and trim, the shared styles' sweep, the counts' reset
//! and gauges (the region counts and the members drawn among them), and
//! what `update.rs` `shown_kept` does, on the paint where the document
//! holds it. It returns before the last paint's
//! regions are released (`update.rs` `update_pass`), so that paint goes on
//! answering for region members. Debug builds run the full update instead,
//! held to doing nothing by `check`, so a change made without a note
//! fails in whichever test makes it; tests of the shortcut itself force
//! it (`forcing_the_shortcut`, debug test builds) and compare it with the
//! full update. The check compares the paint's revision and the update's
//! counts, so work no count records (the text cache's aging, the a11y
//! slots touched) is held only through the revision.

#[cfg(debug_assertions)]
use crate::UpdateCounts;
use crate::document::Document;
use crate::kept_hits::HitsChanged;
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
        let same_view = changes
            .shown_for
            .is_some_and(|shown| same_viewport(shown, viewport));
        let still = !changes.since_update && same_view;
        (still && !self.owes_work()).then(|| painted.revision())
    }

    /// Whether the next update owes work whatever was noted: nodes to
    /// check again (`listen` and `declare_events` mark them, and change
    /// only what is refused, so they note nothing), boxes marked, styles
    /// dirty, no boxes kept to build on, or a sheet's refusal to report
    /// (one refused by its hash adds nothing and notes nothing,
    /// `Sheets::add_compiled`).
    fn owes_work(&self) -> bool {
        !self.checks.none_owed()
            || !self.boxes.marks.is_empty()
            || !self.dirty.is_empty()
            || !self.boxes.holds_boxes()
            || !self.sheets.refused().is_empty()
    }

    /// The quiet update's shortcut: `kept`, the last paint, kept whole
    /// as the full update keeps it (`kept_paint.rs` `keep`), with the
    /// text cache's update and trim, the shared styles' sweep and the
    /// counts' gauges as the full update leaves them; `layout_calls`
    /// stays 0, as nothing is asked.
    pub(super) fn keep_quiet(&mut self, viewport: Viewport) -> &Painted {
        // tessellations made outside this update are not its own
        self.shapes.borrow_mut().cache.take_tessellated();
        // changed where it is kept: the paint is large, and moving it
        // out of the document and back was 1,532 of this update's
        // 14,446 instructions (docs/perf/microbench.md, E721)
        let kept = self.painted.as_mut().expect("a quiet update holds a paint");
        self.texts.begin(kept.shown_texts());
        kept.hits_changed = HitsChanged::Known(Vec::new());
        kept.frames_worked = 0;
        debug_assert!(
            !matches!(kept.regions, crate::painted::members::SharedRegions::Taken),
            "the shortcut keeps a paint whose regions were released: it returns before `release_regions` \
             (update.rs update_pass); reproduce: cargo nextest run -p vapors-elements layout::region::quiet_tests"
        );
        // no member is drawn, as where the full update keeps the paint
        // (`kept_paint.rs` `keep`)
        kept.members_drawn = 0;
        self.counts.lanes_framed = kept.from.lanes_framed();
        // every paint the document keeps went through
        // `keep_runtime_shapes`, and neither is replaced without a note
        debug_assert!(
            kept.shapes.is_some() && kept.rows.is_some() == self.row_defer.asked().is_some(),
            "the kept paint does not share the document's shapes and rows (update.rs \
             keep_runtime_shapes); reproduce: cargo nextest run -p vapors-elements quiet"
        );
        self.boxes.reset_region_counts();
        self.sweep_shared_styles();
        #[cfg(test)]
        self.boxes.last_laid_out.clear();
        self.count_shapes();
        self.shown_kept(viewport);
        self.painted.as_ref().expect("the shortcut keeps the paint")
    }

    /// Sweeps the shared styles a reclaim or the last update with work
    /// released, as the full update's restyle does (`restyle_pass.rs`,
    /// `reclaim.rs`), unless the last sweep dropped nothing and nothing
    /// was released since (`Shared::sweep_if_owed`), and gauges the live
    /// styles left, as it does.
    fn sweep_shared_styles(&mut self) {
        let kept_styles = self.kept.as_mut().expect("a paint is kept with its styles");
        kept_styles.shared.sweep_if_owed();
        self.counts.styles_live = kept_styles.styles.live();
    }
}

/// Whether `a` and `b` are the same viewport to every compare the full
/// update makes of one: by bits, as the box rebuild compares the scale
/// (`layout/rebuild.rs`), so 0.0 and -0.0 differ; and by `==`, as the
/// paint compares the scale (`PaintedFrom::shows`), so a NaN differs
/// from itself and is never quiet. Width and height are held to the
/// same compares, which may send an update the full path would have
/// found quiet to it, never the other way.
fn same_viewport(a: Viewport, b: Viewport) -> bool {
    let bits = |v: Viewport| [v.width, v.height, v.scale].map(f32::to_bits);
    a == b && bits(a) == bits(b)
}

/// Whether a quiet update takes the shortcut: always in release builds;
/// in debug builds, which check the full update instead, only where a
/// test forces it.
pub(super) fn takes_shortcut() -> bool {
    cfg!(not(debug_assertions)) || forced()
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn forced() -> bool {
    FORCED.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn forced() -> bool {
    false
}

/// Runs `body` with every quiet update on this thread taking the
/// shortcut, as release builds do; the forcing before it comes back
/// after, `body` panicking or not.
#[cfg(test)]
pub(crate) fn forcing_the_shortcut<T>(body: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCED.with(|forced| forced.set(self.0));
        }
    }
    let _restore = Restore(FORCED.with(|forced| forced.replace(true)));
    body()
}

/// The counts an update that did nothing reports: the gauges of what is
/// held (`styles_live`, `shapes_live`, `shape_slots`, and the lanes
/// kept framed, `lanes_framed`), and the layout asks Taffy answers
/// from its caches (`layout_calls` counts cache hits; `boxes_laid_out`,
/// the boxes laid out, stays 0).
#[cfg(debug_assertions)]
fn as_quiet(counts: &UpdateCounts) -> UpdateCounts {
    UpdateCounts {
        styles_live: counts.styles_live,
        shapes_live: counts.shapes_live,
        shape_slots: counts.shape_slots,
        lanes_framed: counts.lanes_framed,
        layout_calls: counts.layout_calls,
        ..UpdateCounts::default()
    }
}

/// Panics, showing this update's counts beside what a quiet update
/// reports, unless an update that started quiet (`quiet` holds the
/// paint's revision then) kept the last paint whole and did no work.
#[cfg(debug_assertions)]
pub(crate) fn check(quiet: Option<u64>, counts: &UpdateCounts, painted: &Painted) {
    let Some(revision) = quiet else { return };
    assert_eq!(
        (painted.revision(), *counts),
        (revision, as_quiet(counts)),
        "an update with nothing noted since the last did work or painted anew: a write changed \
         what the update reads without `note_change` (update.rs), work was owed that \
         `owes_work` has no term for, or the viewport test misses an input (update_quiet.rs); \
         the left pair is this update's; reproduce with the failing test, or cargo nextest run -p vapors-elements update::quiet"
    );
}

#[cfg(test)]
#[path = "update_quiet_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "update_quiet_owed_tests.rs"]
mod owed_tests;

// Relaxed: release test builds take the shortcut on every quiet update,
// so the twins' full update would too, and the twins run in debug test
// builds only. A test-only switch that forces the full update in release
// would retire this.
#[cfg(all(test, debug_assertions))]
#[path = "update_quiet_shortcut_tests.rs"]
mod shortcut_tests;

#[cfg(all(test, debug_assertions))]
#[path = "update_quiet_shortcut_pages.rs"]
mod shortcut_pages;
