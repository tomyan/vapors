//! Parley layouts kept between updates (F2c S7), in two maps. A run is
//! shaped once per text, styles, visibility, span positions and scale
//! (`text_key.rs`), whichever node holds it, so equal runs share one
//! shaping; each layout is that shaping broken at one width, kept by
//! the same and the width. Measuring and painting ask for layouts, and
//! only a run that changed is shaped or broken again. A hit needs the
//! whole key equal, not only its hash.
//! A start-aligned run at a width its max-content layout fits in, as
//! the line breaker judges it (`vapors_text::fits`), takes that
//! layout: its lines and glyphs would be the same. Justify is
//! left out deliberately, to be conservative. Runs with a negative or
//! NaN letter spacing are left out too. A reused layout differs from a
//! fresh one in parley's `layout_max_advance` (`f32::MAX`) and in each
//! line's `inline_max_coord` (the content width); nothing in vapors
//! reads either, but a reader of those fields would see the difference.
//! Reuse compares widths in device pixels, so at a fractional scale
//! rounding may stop it firing: a performance limit, not a correctness
//! one.
//! An entry records the update that last asked for it. A layout asked
//! for marks its shaping asked too, so a later width breaks it without
//! shaping again.
//!
//! Byte-bounded: each entry carries an estimate of
//! its own bytes, fixed when inserted; a kept layout holds no shaping,
//! so each byte is counted once. One budget, `TEXT_CAP_BYTES`, bounds the
//! unheld bytes of both maps together (`text_budget.rs` decides when a
//! trim runs). A trim measures what the paint holds, stamps each held
//! layout and its shaping as asked now (kept parts never ask for what
//! the paint shows, so once unheld it is not taken for the oldest, and
//! a later width finds the shaping), and drops the oldest unheld
//! entries of either map asked before its start (`text_kept.rs`).
//!
//! An over-cap trim, at an update's start or once an update on an
//! insert, leaves at most three quarters of the cap of entries the last
//! update and this one did not ask for. A shrink, a paint showing under
//! half of the most shown since the last shrink trim, trims to the cap
//! at the update s that first sees it (the held bytes measured with the
//! hidden text unheld), and is freed at the start of s + `GRACE`, unless
//! the shown count comes back: everything the updates before s asked
//! for that nothing holds goes, whether or not anything trimmed before,
//! and then the cap trim if the maps are still over.
//!
//! Bound after any trim, and its limits: `text_budget.rs`.
//!
//! Cost: a trim is one pass over both maps plus the entries it drops.
//! An update's start is O(1) unless a trim runs; in the steady state
//! (under the cap, no shrink) none does. While the entries asked by the
//! last two updates alone exceed the cap, every update trims.

use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout, Shaped, fits};

use super::inline::InlineRun;
#[cfg(test)]
use super::measure::text_layout;
use super::measure::text_shaped;
use super::text_kept::{Held, Kept, trim_pair};
pub(crate) use super::text_key::Key;
use super::text_key::{KeyLike, KeyRef, ShapeKey, ShapeRef};

/// A kept layout and the key its shaping is kept by.
#[derive(Clone)]
struct Laid {
    layout: Rc<Layout>,
    shape: Rc<ShapeKey>,
}

impl Held for Laid {
    /// A kept paint holds the layouts it shows; the shape key is the
    /// cache's own.
    fn held(&self) -> bool {
        self.layout.held()
    }
}

/// The estimated unheld bytes both maps may keep together, each entry
/// counted once.
pub(crate) const TEXT_CAP_BYTES: usize = 64 << 20;

/// An entry's estimated bytes, fixed and per byte of its text: a linear
/// fit of the heap bytes a counting allocator measured for 200 runs at
/// each of 4, 16, 64 and 256 bytes, each run one line of five-digit
/// words and spaces (`00042 00042 …`, cut to length, so `0004` at 4;
/// ASCII, left to right) in the bench's `DejaVu Sans` at 14 px and scale
/// 1 (`docs/perf/bounded-text-cache-2026-12-24.md`). Other scripts,
/// fonts and wrapped text were not measured.
const SHAPING_BYTES: (usize, usize) = (2_290, 49);
const LAYOUT_BYTES: (usize, usize) = (1_960, 49);

/// The bytes a shaping of `text` is estimated to hold.
fn shaping_estimate(text: &str) -> usize {
    SHAPING_BYTES.0 + SHAPING_BYTES.1 * text.len()
}

/// The bytes a layout of `text` is estimated to hold.
fn layout_estimate(text: &str) -> usize {
    LAYOUT_BYTES.0 + LAYOUT_BYTES.1 * text.len()
}

/// The layouts kept, and the shaped runs they were broken from.
#[derive(Clone)]
pub(crate) struct TextCache {
    layouts: Kept<Key, Laid>,
    shapes: Kept<Rc<ShapeKey>, Rc<Shaped>>,
    budget: Budget,
    built: usize,
    shaped: usize,
}

impl Default for TextCache {
    fn default() -> Self {
        Self::with_cap(TEXT_CAP_BYTES)
    }
}

impl TextCache {
    /// An empty cache whose maps keep `cap` unheld bytes together.
    pub(crate) fn with_cap(cap: usize) -> Self {
        Self {
            layouts: Kept::default(),
            shapes: Kept::default(),
            budget: Budget::new(cap),
            built: 0,
            shaped: 0,
        }
    }

    /// Both maps' estimated bytes.
    fn bytes(&self) -> usize {
        self.layouts.bytes() + self.shapes.bytes()
    }

    /// Runs `trim` over both maps, each held layout keeping its shaping.
    fn trim(&mut self, trim: Option<Trim>) {
        let Some(trim) = trim else { return };
        let trimmed = trim_pair(
            &mut self.layouts,
            &mut self.shapes,
            trim.since,
            trim.target,
            |laid| Some(&laid.shape),
        );
        self.budget.trimmed(trimmed);
        if trim.then_cap {
            let cap_trim = self.budget.over_cap(self.bytes());
            self.trim(cap_trim);
        }
    }

    /// After an insert: the budget's trim, if it calls for one.
    fn inserted(&mut self) {
        let trim = self.budget.inserted(self.bytes());
        self.trim(trim);
    }

    /// `run` laid out at `width` CSS pixels at `scale`: kept, or broken
    /// now from its shaping, kept or done now.
    pub(crate) fn layout(
        &mut self,
        fonts: &mut FontSystem,
        scale: f32,
        run: &InlineRun,
        width: Option<f32>,
    ) -> Rc<Layout> {
        // asked by the run as it stands: a kept layout is found without
        // an owned key, which copies the run's text
        let shape = ShapeRef::of(run, scale);
        let found = self
            .kept(&KeyRef::at(&shape, width))
            .or_else(|| self.unwrapped(run, &shape, width));
        if let Some(layout) = found {
            return layout;
        }
        let key = Key::of(run, width, scale);
        let shape = Rc::clone(key.shape());
        let shaped = self.shaped_run(fonts, scale, run, &shape);
        self.built += 1;
        let layout = Rc::new(shaped.lay_out(width, run.style.align));
        // one answer with inline_check.rs, which refuses every line the
        // text crate cannot place as Blink does before it is laid out
        if let Some(why) = layout.baseline_refusal() {
            panic!("a run inline_check.rs let through cannot be placed as Blink places it: {why}");
        }
        let laid = Laid {
            layout: Rc::clone(&layout),
            shape,
        };
        self.layouts.insert(key, laid, layout_estimate(&run.text));
        self.inserted();
        layout
    }

    /// `run` shaped at `scale`: kept by `key`, or shaped now.
    fn shaped_run(
        &mut self,
        fonts: &mut FontSystem,
        scale: f32,
        run: &InlineRun,
        key: &Rc<ShapeKey>,
    ) -> Rc<Shaped> {
        if let Some(shaped) = self.shapes.asked(key) {
            return Rc::clone(shaped);
        }
        self.shaped += 1;
        let shaped = Rc::new(text_shaped(fonts, scale, run));
        self.shapes.insert(
            Rc::clone(key),
            Rc::clone(&shaped),
            shaping_estimate(&run.text),
        );
        self.inserted();
        shaped
    }

    /// `run`'s max-content layout, kept, when laying it out at `width`
    /// would give the same. It is not kept again by the width: two map
    /// entries holding one layout would each count as a holder of the
    /// other, and a sweep would never drop either. The conditions: the
    /// run is start-aligned, so its lines do not move within the width,
    /// and every line fits `width` (`vapors_text::fits`), so none
    /// breaks. The layout's `layout_max_advance` and each line's
    /// `inline_max_coord` are those of the max-content layout, not of
    /// one built at `width`.
    fn unwrapped(
        &mut self,
        run: &InlineRun,
        shape: &ShapeRef<'_>,
        width: Option<f32>,
    ) -> Option<Rc<Layout>> {
        let width = width?;
        if !reusable(run) {
            return None;
        }
        let layout = self.kept(&KeyRef::at(shape, None))?;
        fits(layout.width(), width * layout.scale()).then_some(layout)
    }

    /// The layout kept by `key`, recorded as asked for this update with
    /// its shaping: a live layout keeps its shaping live, for the next
    /// width. The shaping is asked for by the key the layout's entry
    /// holds: the same `Rc` as the map's for the layout whose build shaped
    /// the run, whose lookup then compares no parts (`text_key.rs`, `Key`).
    fn kept(&mut self, key: &KeyRef<'_>) -> Option<Rc<Layout>> {
        let key: &dyn KeyLike = key;
        let laid = self.layouts.asked(key)?;
        self.shapes.asked(&laid.shape);
        Some(Rc::clone(&laid.layout))
    }

    /// Starts an update, the last one's paint showing `shown` texts.
    pub(crate) fn begin(&mut self, shown: usize) {
        self.built = 0;
        self.shaped = 0;
        let update = self.layouts.begin();
        assert_eq!(
            update,
            self.shapes.begin(),
            "the maps' update counts disagree"
        );
        let trim = self.budget.begin(update, shown, self.bytes());
        self.trim(trim);
    }

    /// How many layouts this update built rather than kept.
    pub(crate) fn built(&self) -> usize {
        self.built
    }

    /// How many runs this update shaped rather than kept.
    pub(crate) fn shaped(&self) -> usize {
        self.shaped
    }
}

/// Whether a max-content layout of `run` can stand in for one at a
/// width: it is start-aligned, so its lines do not move within the
/// width, and its x only grows along a line
/// (`InlineRun::advances_forward`), so no position mid-line passes a
/// width its final width fits.
fn reusable(run: &InlineRun) -> bool {
    matches!(run.style.align, Align::Start) && run.advances_forward()
}

#[cfg(test)]
#[path = "text_cache_bytes.rs"]
mod bytes;

#[path = "text_budget.rs"]
mod budget;
use budget::{Budget, Trim};

#[cfg(test)]
#[path = "text_cache_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "text_cache_age_tests.rs"]
mod age_tests;

#[cfg(test)]
#[path = "text_cache_bounded_tests.rs"]
mod bounded_tests;

#[cfg(test)]
#[path = "text_cache_accounting_tests.rs"]
mod accounting_tests;

#[cfg(test)]
#[path = "text_cache_shape_tests.rs"]
mod shape_tests;
