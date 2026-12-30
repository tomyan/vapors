//! Compact roots the style pass refused (N1 §3.2). `restyle_one` records
//! each refused root and leaves the tree as it is; after the restyle,
//! each is materialised, and one bounded round checks and restyles the
//! new nodes and whatever the materialise marked, adding to the first
//! round's kept state, so layout meets the rows as ordinary ones in the
//! same update.

use vapors_css::cascade::tracking_viewport_reads;
use vapors_dom::NodeId;

use crate::check::nodes;
use crate::document::Document;
use crate::dom_keyed::instance::select::RefusedRoot;
use crate::error::ElementError;
use crate::restyle::Dirty;
use crate::restyle_check::Checked;
use crate::update::Viewport;

impl Document {
    /// Materialises the compact roots the restyle refused and restyles
    /// them in one round. On a refusal of the round, the next update
    /// restyles everything, and `errors` holds the refusal.
    /// When roots were materialised, `errors` is collected again, so the
    /// new nodes' tree and style-attribute refusals join it in document
    /// order. Whether the update goes on.
    pub(crate) fn styled_refused(
        &mut self,
        viewport: Viewport,
        errors: &mut Vec<ElementError>,
    ) -> bool {
        let roots = std::mem::take(&mut self.instances.compact.refused_roots);
        if roots.is_empty() {
            return true;
        }
        if let Err(error) = self.restyle_materialised(&roots, viewport) {
            self.dirty.everything();
            self.counts.forget_styles();
            self.instances.compact.refused_roots.clear();
            errors.push(error);
            return false;
        }
        *errors = self.tree_refusals();
        errors.extend_from_slice(self.sheets.refused());
        let unparsed = self.style_attribute_refusals();
        errors.extend(unparsed.iter().cloned());
        unparsed.is_empty()
    }

    /// `roots` made ordinary, their new nodes tree-checked and restyled
    /// with every mark the materialise wrote, none left for the next
    /// update.
    // COLD: this path never runs with selection off, and with selection on
    // only when the style pass refused a row. Inlined into `styled` (one
    // caller), it raised the judged microbench's instruction counts with
    // selection off by 1.07% on hide and 0.53% on show against the base,
    // which the same slice without the round's viewport tracking and sweep
    // did not (+0.05%, +0.21%); `#[cold]` keeps it out of `styled`.
    #[cold]
    fn restyle_materialised(
        &mut self,
        refused: &[RefusedRoot],
        viewport: Viewport,
    ) -> Result<(), ElementError> {
        // `restyle_marked` resets the marks and `restyle_one` writes none,
        // so every mark here is the materialise's
        debug_assert!(
            self.dirty.is_empty(),
            "marks before the materialise (restyle_refused.rs)"
        );
        for &each in refused {
            self.materialise_refused(each);
        }
        let roots: Vec<NodeId> = refused.iter().map(|each| each.root).collect();
        self.recheck_materialised(&roots);
        let count = self.restyle_round(&roots, viewport)?;
        self.counts.elements_restyled += count;
        let left = std::mem::take(&mut self.instances.compact.refused_roots);
        assert!(
            left.is_empty(),
            "compact roots {left:?} were refused after the round that materialised {roots:?}: a materialised \
             root is ordinary, and an admitted one was admitted with these styles (restyle_refused.rs)"
        );
        Ok(())
    }

    /// The tree checks of the materialised subtrees, counted with the
    /// first round's (`recheck_tree` sets the count).
    fn recheck_materialised(&mut self, roots: &[NodeId]) {
        let first = self.counts.nodes_checked;
        let new: Vec<NodeId> = roots
            .iter()
            .flat_map(|&root| nodes(&self.arena, root))
            .collect();
        self.recheck_tree(&new);
        self.counts.nodes_checked += first;
    }

    /// Restyles the materialised subtrees and what the materialise marked
    /// (an ancestor a `:has()` rule reaches, an `:empty` root, siblings)
    /// in one pass, so a root its mark also names is restyled once; keeps
    /// the result as the first round does (`restyle_pass.rs` `restyle`):
    /// its viewport-size reads, its shared styles swept, the live count,
    /// and in debug builds the kept styles checked against fresh ones (the
    /// inserts narrowed this restyle). How many elements.
    fn restyle_round(
        &mut self,
        roots: &[NodeId],
        viewport: Viewport,
    ) -> Result<usize, ElementError> {
        #[cfg(test)]
        if let Some(at @ crate::dom_keyed::instance::select::FailAt::Round) =
            self.instances.compact.fail
        {
            // stands for a root a failing round recorded
            let root = roots[0];
            (self.instances.compact.refused_roots).push(RefusedRoot { root, later: false });
            return Err(crate::dom_keyed::instance::select::injected(at));
        }
        for &root in roots {
            self.dirty.subtree(root);
        }
        let (restyled, read) = tracking_viewport_reads(|| self.restyle_marks(viewport));
        let count = restyled?;
        let kept = self.kept.as_mut().expect("the first round set it");
        kept.read_viewport_size |= read;
        if cfg!(debug_assertions) {
            let why = Checked {
                narrowed: true,
                resized_from: None,
            };
            self.check_kept_styles(viewport, why);
        }
        let kept = self.kept.as_mut().expect("the first round set it");
        kept.shared.sweep();
        self.counts.styles_live = kept.styles.live();
        Ok(count)
    }

    /// Restyles what is marked, the whole document when everything is,
    /// and clears the marks; how many elements.
    fn restyle_marks(&mut self, viewport: Viewport) -> Result<usize, ElementError> {
        let count = if self.dirty.all {
            self.restyle_subtree(self.root(), viewport)
        } else {
            let (marked, singles) = self.dirty_roots();
            self.restyle_all(&marked, &singles, viewport)
        };
        self.dirty = Dirty::default();
        count
    }
}
