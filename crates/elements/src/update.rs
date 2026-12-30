//! An update: check the tree, compute styles, read them, lay out and
//! paint. Every refusal found on the way is returned together, and a
//! refused update paints nothing. Each of the three phases runs in a
//! `tracing` span named `update phase`, its `phase` field `style`,
//! `layout` or `paint`, for a reader of the spans (`crates/perf`).

use vapors_dom::NodeId;

use crate::changed_slots::ChangedSlots;
use crate::check::describe;
use crate::document::Document;
use crate::error::ElementError;
use crate::painted::Painted;
use crate::style::Refusal;

/// What the window or canvas gives the document each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Width in CSS pixels.
    pub width: f32,
    /// Height in CSS pixels.
    pub height: f32,
    /// Device pixels per CSS pixel.
    pub scale: f32,
}

/// Whether anything shown may have changed since the app last asked
/// ([`Document::take_changed`]) and since the last update; both, for a
/// new document. And the viewport the last paint was made for, until a
/// change is noted (`update_quiet.rs`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Changes {
    pub(crate) since_asked: bool,
    pub(crate) since_update: bool,
    pub(crate) shown_for: Option<Viewport>,
}

impl Default for Changes {
    fn default() -> Self {
        Self {
            since_asked: true,
            since_update: true,
            shown_for: None,
        }
    }
}

impl Document {
    /// Styles, lays out and paints the document for `viewport`.
    ///
    /// # Errors
    ///
    /// Every refusal in the tree and its styles: unimplemented tags,
    /// listeners for events never fired, stylesheets that do not compute,
    /// and properties or values the tree does not implement yet. Nothing
    /// is painted then, and the previous result is dropped.
    ///
    /// # Panics
    /// Only on a bug in this crate: a restyle that succeeds always keeps
    /// the styles layout reads.
    pub fn update(&mut self, viewport: Viewport) -> Result<&Painted, Vec<ElementError>> {
        // read before the last paint is taken: it needs one
        let quiet = self.quiet(viewport);
        if self.rows_settled(quiet) {
            return self.update_pass(viewport, quiet);
        }
        self.update_deferring(viewport)?;
        Ok(self.painted.as_ref().expect("an update keeps its paint"))
    }

    /// One pass of an update, `quiet` what [`Self::quiet`] answers now:
    /// all of it for a document that defers no rows (`row_defer.rs`).
    pub(crate) fn update_pass(
        &mut self,
        viewport: Viewport,
        quiet: Option<u64>,
    ) -> Result<&Painted, Vec<ElementError>> {
        self.counts = crate::UpdateCounts::default();
        let refused = self.take_hit_refusals();
        if !refused.is_empty() {
            self.painted = None;
            return Err(refused);
        }
        if quiet.is_some() && quiet::takes_shortcut() {
            return Ok(self.keep_quiet(viewport));
        }
        let mut last = self.painted.take();
        // the kept regions, unshared, change in place (E600-S6c); after
        // the shortcut's return, which keeps the last paint sharing them
        if let Some(last) = last.as_mut() {
            last.release_regions();
        }
        // tessellations made outside this update are not its own: an
        // acquire between updates, or the shape checks of an update that
        // was refused after layout (which tessellate before refusing), so
        // a refused update's tessellations are not counted anywhere
        self.shapes.borrow_mut().cache.take_tessellated();
        self.texts
            .begin(last.as_ref().map_or(0, Painted::shown_texts));
        let style = tracing::trace_span!("update phase", phase = "style").entered();
        self.styled(viewport)?;
        drop(style);
        self.expect_rows(viewport, last.as_ref());
        let layout = tracing::trace_span!("update phase", phase = "layout").entered();
        let (slotted, rebuilt, written) = self.laid_out(viewport)?;
        #[cfg(test)]
        self.boxes.last_laid_out.clone_from(&written.laid_out);
        let (stackings, patched) = self.stackings(&slotted.boxes, &rebuilt, last.as_mut());
        let mut changed = ChangedSlots::of(rebuilt, last.as_ref(), patched);
        let laid = (&slotted, &stackings);
        let from = self.painted_from(laid, viewport, (last.as_mut(), &written), &mut changed);
        self.svg_shape_refusals(&slotted, &from.placement.rects, viewport.scale)?;
        self.release_unplaced_ticks(&slotted);
        drop(layout);
        let paint_span = tracing::trace_span!("update phase", phase = "paint").entered();
        let source = (&from, &slotted.lanes);
        let (mut painted, refused) =
            self.paint_or_keep(last, (&slotted.boxes, &stackings), source, &changed);
        drop(paint_span);
        self.refuse_unplaced(&refused.unplaced, &slotted, viewport.scale)?;
        self.refuse_long_chains(&refused.long_chains, &slotted)?;
        self.refuse_rounded(&refused.rounded, &slotted)?;
        self.refuse_undrawn_ticks(&refused.ticks)?;
        self.ax.touch_slots(&changed, &slotted.slots);
        self.counts.boxes_kept = self.boxes.keep(slotted, viewport.scale, &changed.rebuilt);
        (painted.from, painted.stackings) = (from, stackings);
        self.keep_runtime_shapes(&mut painted);
        self.shown_checked(painted, viewport);
        let painted = self.painted.as_ref().expect("shown keeps the paint");
        #[cfg(debug_assertions)]
        quiet::check(quiet, &self.counts, painted);
        Ok(painted)
    }

    /// [`Self::shown`]; debug test builds then check each region against
    /// the record check with regions off (`layout/region_build_check.rs`).
    fn shown_checked(&mut self, painted: Painted, viewport: Viewport) {
        self.shown(painted, viewport);
        #[cfg(all(test, debug_assertions))]
        if self.regions_honoured() {
            self.check_regions_against_fresh(viewport);
        }
    }

    /// Shares the document's shapes with `painted`, and counts the
    /// paths tessellated this update.
    fn keep_runtime_shapes(&mut self, painted: &mut Painted) {
        self.count_shapes();
        painted.shapes = Some(std::rc::Rc::clone(&self.shapes));
        self.row_defer.share(&mut painted.rows);
    }

    /// Counts the paths tessellated this update and the shapes live.
    fn count_shapes(&mut self) {
        let mut shapes = self.shapes.borrow_mut();
        self.counts.shapes_tessellated = shapes.cache.take_tessellated();
        (self.counts.shapes_live, self.counts.shape_slots) = shapes.cache.counts();
    }

    /// Keeps `painted`, made for `viewport`, as the last update's
    /// result, and moves the hover to what it shows.
    fn shown(&mut self, painted: Painted, viewport: Viewport) {
        self.painted = Some(painted);
        self.shown_kept(viewport);
    }

    /// [`Self::shown`] for the paint the document holds.
    fn shown_kept(&mut self, viewport: Viewport) {
        // Cleared before the rehover: a hover it moves is a change this
        // update did not restyle, so the a11y tree refuses until the next.
        self.changes.since_update = false;
        self.changes.shown_for = Some(viewport);
        self.settle.due = true;
        // while an update's passes run the hover stands: it moves once,
        // after the last (`layout/row_defer_passes.rs`)
        if !self.row_defer.holds_hover() {
            self.rehover_kept();
        }
        // text that only a paint before this one held is unheld now;
        // the trim runs before this update returns
        let painted = self.painted.as_ref().expect("a paint is kept");
        self.texts.painted(painted.shown_texts());
    }

    /// Notes a change to anything shown, for [`Document::take_changed`]
    /// and for what reads the last update (the a11y tree).
    pub(crate) fn note_change(&mut self) {
        self.changes = Changes::default();
    }

    /// Whether anything shown changed since the last update: the a11y
    /// tree and the mirror's take read the last update and refuse while
    /// this holds, so a host's own steps after an update (the focus
    /// fixup's blur, the rehover under a resting pointer) are followed
    /// by another update when they changed something.
    #[must_use]
    pub fn changed_since_update(&self) -> bool {
        self.changes.since_update
    }

    /// The last successful update's result, if the document has not
    /// failed an update since.
    #[must_use]
    pub fn painted(&self) -> Option<&Painted> {
        self.painted.as_ref()
    }

    /// Checks the tree and restyles what changed, checking again only
    /// the elements changed since the last update (`style_checks`).
    /// The style pass alone, for tests that judge used styles a layout
    /// would refuse (the compact verdict's tests).
    #[cfg(all(test, feature = "e712-node-free"))]
    pub(crate) fn styled_for_tests(&mut self, viewport: Viewport) -> Result<(), Vec<ElementError>> {
        self.styled(viewport)
    }

    fn styled(&mut self, viewport: Viewport) -> Result<(), Vec<ElementError>> {
        let (touched, gathered) = self.touched();
        self.counts.added_nodes_gathered = gathered;
        self.recheck_tree(&touched);
        let mut errors = self.tree_refusals();
        errors.extend_from_slice(self.sheets.refused());
        let unparsed = self.style_attribute_refusals();
        if !unparsed.is_empty() {
            errors.extend(unparsed);
            return Err(errors);
        }
        if let Err(failed) = self.restyle(viewport) {
            self.instances.compact.refused_roots.clear();
            errors.extend(failed);
            return Err(errors);
        }
        if !self.styled_refused(viewport, &mut errors) {
            return Err(errors);
        }
        let rechecked = self.rechecked(touched);
        self.recheck_styled(rechecked, viewport.scale);
        self.checks.checked();
        errors.extend(self.all_styled_refusals(viewport.scale));
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

impl Document {
    pub(crate) fn unhonoured(
        &self,
        node: NodeId,
        refusals: Vec<Refusal>,
    ) -> impl Iterator<Item = ElementError> {
        let element = describe(&self.arena, node);
        refusals.into_iter().map(move |r| ElementError::Unhonoured {
            element: element.clone(),
            property: r.property,
            value: r.value,
            reason: r.reason,
            declared: r.declared.map(|(sheet, at)| {
                format!("{}:{}:{}", self.sheets.name(sheet), at.line, at.column)
            }),
        })
    }
}

pub(crate) use crate::viewport_signals::environment_of as environment;

#[path = "update_quiet.rs"]
mod quiet;

// for the tests of what the shortcut leaves in region state
// (`layout/region_quiet_tests.rs`)
#[cfg(test)]
pub(crate) use quiet::forcing_the_shortcut;

#[cfg(test)]
#[path = "update_text_trim_tests.rs"]
mod text_trim_tests;
