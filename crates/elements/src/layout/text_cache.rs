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
//! An entry records the update that last asked for it. A sweep drops
//! those older than the last update that nothing else holds (a kept
//! paint holds the layouts it shows; nothing outside holds a shaping,
//! a layout holds its own copy). Both maps follow the rules below
//! (`text_kept.rs`), each counting its own entries, so the shapings
//! kept are bounded as the layouts are. A layout asked for marks its
//! shaping asked too, so a shaping lives as long as a layout of it is
//! asked for, and a later width breaks it without shaping again.
//!
//! When a map starts an update above four times the previous live
//! count (runs asked for or shown, whichever is larger), sweep it at
//! the end of this update, including on refusal. Restoring a filtered
//! list can then reuse matching text. Until that sweep the map holds
//! at most its starting entries plus this update's distinct inserts.
//! A list that stays small loses unheld older entries in the same update.
//!
//! Otherwise sweep on insertion when the map has doubled since the
//! last sweep. Each such scan follows at least as many inserts as the
//! last sweep left entries, so the cost per insert is amortised O(1).

use std::rc::Rc;

use vapors_text::{Align, FontSystem, Layout, Shaped, fits};

use super::inline::InlineRun;
#[cfg(test)]
use super::measure::text_layout;
use super::measure::text_shaped;
use super::text_kept::{Held, Kept};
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

/// The layouts kept, and the shaped runs they were broken from.
#[derive(Clone, Default)]
pub(crate) struct TextCache {
    layouts: Kept<Key, Laid>,
    shapes: Kept<Rc<ShapeKey>, Rc<Shaped>>,
    built: usize,
    shaped: usize,
}

impl TextCache {
    /// Reject absent shapes before allocating replacements. A collision
    /// or another width can only delay eviction until finish.
    pub(super) fn prepare<'a>(&mut self, runs: impl Iterator<Item = &'a InlineRun>, scale: f32) {
        if !self.layouts.sweep_due && !self.shapes.sweep_due {
            return;
        }
        let incoming: rustc_hash::FxHashSet<_> = runs
            .map(|run| super::text_key::run_hash(run, scale.to_bits()))
            .collect();
        self.layouts
            .prune(|key| incoming.contains(&key.shape().fingerprint()));
        self.shapes
            .prune(|key| incoming.contains(&key.fingerprint()));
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
        self.layouts.insert(key, laid);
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
        self.shapes.insert(Rc::clone(key), Rc::clone(&shaped));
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
        self.layouts.begin(shown);
        self.shapes.begin(shown);
    }

    pub(crate) fn finish(&mut self) {
        self.layouts.finish();
        self.shapes.finish();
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
#[path = "text_cache_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "text_cache_age_tests.rs"]
mod age_tests;

#[cfg(test)]
#[path = "text_cache_shape_tests.rs"]
mod shape_tests;
