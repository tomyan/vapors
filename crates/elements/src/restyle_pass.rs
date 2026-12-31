//! The restyle pass: the marked subtrees and elements restyled against
//! the styles kept for their parents (see `restyle`).

use crate::node_map::{NodeMap, NodeSet};
use crate::style::UsedMap;

use vapors_css::cascade::tracking_viewport_reads;
use vapors_dom::NodeId;

use crate::document::Document;
use crate::dom_keyed::instance::select::{Admits, RefusedRoot};
use crate::error::ElementError;
use crate::restyle::{Dirty, Kept};
use crate::restyle_check::Checked;
use crate::style::Styles;
use crate::update::{Viewport, environment};

impl Document {
    /// Restyles what is marked, or everything when the sheets changed
    /// or the kept styles are stale at `viewport` (`Kept::stale_at`: a
    /// scale change, or a size change after a kept style read the
    /// viewport size); keeps the result, how many were restyled, and
    /// whether this restyle read the viewport size.
    ///
    /// # Errors
    /// A computed style that does not compute (an unresolved `var()`);
    /// the next update then restyles everything.
    pub(crate) fn restyle(&mut self, viewport: Viewport) -> Result<(), Vec<ElementError>> {
        assert!(
            self.instances.compact.refused_roots.is_empty(),
            "the refused compact roots of an earlier update were left (restyle_refused.rs)"
        );
        let fresh = self.dirty.all || self.kept.as_ref().is_none_or(|k| k.stale_at(viewport));
        // a fresh restyle restyles every element: removals' records go
        // unmarked with the rest of `Dirty` (`restyle_marked`)
        if !fresh {
            self.mark_removed_runs();
        }
        // Debug builds restyle the whole document again and compare it
        // with the kept styles (`restyle_check.rs`) after an element
        // insert or remove narrowed the restyle, and after a size
        // change kept the styles: O(elements) there, though
        // `elements_restyled` still counts the narrowed set. Release
        // builds skip it. It runs outside the tracking below: its reads
        // are not the kept styles'.
        // RELAXED: in a release build nothing checks that a style kept
        // across a size change read no viewport size; the reason and
        // what retires it are in `vapors_css`'s `viewport_reads.rs`.
        let resized = |k: &Kept| k.resized_to(viewport).then_some(k.viewport);
        let why = Checked {
            narrowed: self.dirty.narrowed,
            resized_from: self.kept.as_ref().and_then(resized),
        };
        let check = cfg!(debug_assertions) && !fresh && why.any();
        let (restyled, read) = tracking_viewport_reads(|| self.restyle_marked(fresh, viewport));
        match restyled {
            Ok(count) => {
                self.counts.elements_restyled = count;
                let kept = self.kept.as_mut().expect("restyle_marked sets it");
                kept.read_viewport_size |= read;
                if check {
                    self.check_kept_styles(viewport, why);
                }
                let kept = self.kept.as_mut().expect("restyle_marked sets it");
                kept.shared.sweep_before_layout();
                self.counts.styles_live = kept.styles.live();
                Ok(())
            }
            Err(error) => {
                self.dirty.everything();
                self.counts.forget_styles();
                Err(vec![error])
            }
        }
    }

    /// Starts the kept styles afresh at `viewport`, or moves them to
    /// it, and restyles what is marked; how many elements.
    fn restyle_marked(&mut self, fresh: bool, viewport: Viewport) -> Result<usize, ElementError> {
        let (roots, singles) = if fresh {
            self.kept = Some(self.fresh_kept(viewport));
            (vec![self.root()], Vec::new())
        } else {
            self.kept.as_mut().expect("not fresh").viewport = viewport;
            self.dirty_roots()
        };
        self.dirty = Dirty::default();
        self.kept
            .as_mut()
            .expect("set above or by an earlier update")
            .forget_restyled();
        // before any refusal below, so a refused update keeps them
        self.keep_seeded();
        self.restyle_all(&roots, &singles, viewport)
    }

    fn restyle_all(
        &mut self,
        roots: &[NodeId],
        singles: &[NodeId],
        viewport: Viewport,
    ) -> Result<usize, ElementError> {
        let mut count = 0;
        for &root in roots {
            count += self.restyle_subtree(root, viewport)?;
        }
        for &node in singles {
            count += self.restyle_element(node, viewport)?;
        }
        Ok(count)
    }

    fn fresh_kept(&self, viewport: Viewport) -> Kept {
        Kept {
            viewport,
            initial: crate::style::initial_style(&self.arena, self.root(), &environment(viewport)),
            styles: Styles::default(),
            used: UsedMap::default(),
            used_forgotten: Vec::new(),
            scene: NodeMap::default(),
            refused: NodeMap::default(),
            restyled_nodes: NodeSet::default(),
            seeded: Vec::new(),
            calcs: crate::layout::Calcs::default(),
            shared: crate::style::Shared::default(),
            read_viewport_size: false,
        }
    }

    /// The marked subtree roots still in the tree, none inside another,
    /// and the marked elements inside none of them, parents first.
    pub(crate) fn dirty_roots(&self) -> (Vec<NodeId>, Vec<NodeId>) {
        let marked: NodeSet = self
            .dirty
            .roots
            .iter()
            .copied()
            .filter(|&n| self.attached(n))
            .collect();
        let covered = |node: NodeId, skip: usize| {
            self.each_in_chain(node)
                .skip(skip)
                .any(|a| marked.contains(&a))
        };
        let mut roots: Vec<NodeId> = marked.iter().copied().filter(|n| !covered(*n, 1)).collect();
        roots.sort_by_key(|node| node.0);
        let mut singles: Vec<NodeId> = self
            .dirty
            .elements
            .iter()
            .copied()
            .filter(|&n| self.attached(n) && !covered(n, 0))
            .collect();
        singles.sort_by_key(|node| (self.each_in_chain(*node).count(), node.0));
        singles.dedup();
        (roots, singles)
    }

    /// Restyles `root` and every element below it, parents first;
    /// returns how many.
    ///
    /// The subtree's elements are listed before any is restyled, as a
    /// restyle cannot run while the tree is being walked; the list is
    /// one the document keeps for it (`Document::restyle_walk`), taken
    /// empty and put back empty, so a subtree makes none of its own.
    fn restyle_subtree(&mut self, root: NodeId, viewport: Viewport) -> Result<usize, ElementError> {
        let mut nodes = std::mem::take(&mut self.restyle_walk);
        if nodes.capacity() == 0 {
            crate::check::note_walk_list();
        }
        debug_assert!(
            nodes.is_empty(),
            "the restyle pass's walk list still holds {} nodes of the subtree restyled before",
            nodes.len()
        );
        nodes.extend(self.arena.each_element_under(root));
        for &node in &nodes {
            self.restyle_one(node, viewport)?;
        }
        let count = nodes.len();
        nodes.clear();
        self.restyle_walk = nodes;
        Ok(count)
    }

    /// Restyles `node` alone; when its style changed, its children's
    /// subtrees too, since what they inherit may have. Returns how many.
    fn restyle_element(&mut self, node: NodeId, viewport: Viewport) -> Result<usize, ElementError> {
        if !self.restyle_one(node, viewport)? {
            return Ok(1);
        }
        let mut count = 1;
        for child in self.arena.children(node) {
            if self.arena.get(child, "restyle").element().is_some() {
                count += self.restyle_subtree(child, viewport)?;
            }
        }
        Ok(count)
    }

    /// Finds and keeps `node`'s styles (`restyle_share`); whether its
    /// computed style changed.
    fn restyle_one(&mut self, node: NodeId, viewport: Viewport) -> Result<bool, ElementError> {
        let (style, path) = self.style_for(node, viewport)?;
        self.counts.count_style(path);
        let kept = self.kept.as_mut().expect("restyle sets it");
        let changed = match kept.styles.rc(node) {
            Some(old) if std::rc::Rc::ptr_eq(old, &style) => false,
            old => old.map(|o| &***o) != Some(&**style),
        };
        kept.styles.set(node, style);
        kept.restyled_nodes.insert(node);
        // a box holding a calc handle points into the replaced style
        if changed || !kept.may_keep_layout(node) {
            self.boxes.marks.mark(node);
        }
        self.keep_used(node, viewport, path);
        // a node-free root's box holds its template elements' boxes, so a
        // change to any of their styles marks it, as its own would
        if self.is_node_free(node) {
            self.restyle_compact(node, viewport)?;
        }
        Ok(changed)
    }

    /// A compact root's template elements restyled; the root marked when
    /// their boxes may move. A row that cannot stay compact, or that the
    /// verdict layout asks refuses, is recorded and made ordinary after
    /// the restyle, which does not change the tree (`restyle_refused.rs`).
    fn restyle_compact(&mut self, root: NodeId, viewport: Viewport) -> Result<(), ElementError> {
        use crate::dom_keyed::instance::restyle::InstanceVerdict;
        #[cfg(feature = "e712-node-free")]
        self.proof_mount_refusal(root)?;
        let admits = match self.restyle_instance(root, viewport)? {
            InstanceVerdict::Styled { mark } => {
                if mark {
                    self.boxes.marks.mark(root);
                }
                if self.proof_mode() {
                    return self.proof_refusal(root);
                }
                self.compact_admits(root)
            }
            InstanceVerdict::NotCompact => Admits::No,
        };
        let later = self.note_compact_verdict(root, admits == Admits::Yes);
        if admits == Admits::No {
            (self.instances.compact.refused_roots).push(RefusedRoot { root, later });
            #[cfg(test)]
            if let Some(at @ crate::dom_keyed::instance::select::FailAt::Restyle) =
                self.instances.compact.fail
            {
                return Err(crate::dom_keyed::instance::select::injected(at));
            }
        }
        Ok(())
    }
}

#[path = "restyle_refused.rs"]
mod refused;

#[cfg(test)]
#[path = "restyle_walk_tests.rs"]
mod walk_tests;
