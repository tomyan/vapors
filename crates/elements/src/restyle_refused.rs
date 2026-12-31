//! Compact roots the style pass refused. `restyle_one` records
//! each refused root and leaves the tree as it is; after the restyle,
//! each is materialised, and a round checks and restyles the new nodes
//! and whatever the materialise marked, adding to the first round's
//! kept state, so layout meets the rows as ordinary ones in the same
//! update. A round may refuse a compact row it restyled (a `:has()` rule
//! that now finds a materialised row's members); those are materialised
//! in another round, until one refuses none.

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

    /// `refused` made ordinary in rounds, each round's new nodes
    /// tree-checked and restyled with every mark its materialise wrote,
    /// until a round refuses no compact row; none left for the next
    /// update.
    ///
    /// Each round that loops makes at least one compact row ordinary, and
    /// nothing makes a row compact inside an update (only a mount does),
    /// so the rounds number at most the compact rows (asserted). Two
    /// rounds at most are expected (debug-asserted): a row refused only
    /// in a round was admitted at the first, so no `:has()` can find its
    /// members (E8, `style/instance_risks.rs`, judges every `:has()` that
    /// could); a compact root answers `:empty` from its template
    /// (`instance_view.rs` `template_empty`), as it does once ordinary;
    /// sibling selectors see the roots, which stay; and its members are
    /// styled as the template was. So making it ordinary changes no
    /// selector match outside it, and the next round refuses nothing.
    /// It also rests on the parser refusing `:has()` inside `:has()`
    /// (`vapors_css` `selector/pseudo.rs` `refuse_nested_has`): with
    /// nesting, a three-round case exists, so lifting that refusal must
    /// revisit this bound. A selector reading descendants that E8 does
    /// not judge would break it too, and could take a round a row: a
    /// whole restyle each with any `:has()` in the sheets.
    // COLD: this path never runs with selection off, and with selection on
    // only when the style pass refused a row; `#[cold]` keeps it out of
    // `styled`, its one caller.
    #[cold]
    fn restyle_materialised(
        &mut self,
        refused: &[RefusedRoot],
        viewport: Viewport,
    ) -> Result<(), ElementError> {
        let bound = self.compact_rows_bound();
        let mut refused = refused.to_vec();
        let mut rounds = 0;
        while !refused.is_empty() {
            rounds += 1;
            assert!(
                rounds <= bound,
                "materialise round {rounds} with at most {bound} compact rows: each round makes one ordinary \
                 and none becomes compact in an update (restyle_refused.rs); reproduce with the failing test"
            );
            self.materialise_round(&refused, viewport)?;
            refused = std::mem::take(&mut self.instances.compact.refused_roots);
        }
        debug_assert!(
            rounds <= 2,
            "{rounds} materialise rounds: a row refused in a round was admitted at the first, so making it \
             ordinary should change no selector match outside it, while the parser refuses nested :has() \
             (restyle_refused.rs restyle_materialised)"
        );
        #[cfg(test)]
        {
            self.instances.compact.rounds = rounds;
        }
        Ok(())
    }

    /// One round: `refused` made ordinary, their new nodes tree-checked
    /// and restyled with every mark the materialise wrote.
    fn materialise_round(
        &mut self,
        refused: &[RefusedRoot],
        viewport: Viewport,
    ) -> Result<(), ElementError> {
        // `restyle_marked` and each round's restyle reset the marks, and
        // `restyle_one` writes none, so every mark here is the
        // materialise's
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
        Ok(())
    }

    /// At least the compact rows in the document, counted without a
    /// walk: those mounted compact and not yet materialised, removed
    /// ones included.
    fn compact_rows_bound(&self) -> usize {
        let counts = &self.instances.compact.counts;
        let made_ordinary = counts.refused_style
            + counts.invalidated
            + counts.materialised_by_mutation
            + counts.late_refusals;
        counts.mounted.checked_sub(made_ordinary).unwrap_or_else(|| {
            panic!(
                "{made_ordinary} compact rows made ordinary of {} mounted compact: a materialise was counted \
                 twice (instance_select.rs CompactCounts)",
                counts.mounted
            )
        })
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
        kept.shared.sweep_before_layout();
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
