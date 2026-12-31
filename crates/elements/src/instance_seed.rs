//! A row made ordinary by a mutation takes its members' computed and
//! used styles from its instance, as its last restyle left them, rather
//! than restyling them (fix 2): the template view answered every
//! selector for a member as its node answers it, so the styles are the
//! node's. Rows a refused-row round or the accessibility mirror make
//! ordinary are not seeded.
//!
//! Why a member's style is its node's: a state rule that could match a
//! member refuses the row (E8, `style/instance_risks.rs`), as does a
//! `:has()` that could find one; the template view answers sibling
//! position over the template's elements under the same parent, which
//! are the member nodes' siblings; members carry only `class` and
//! `style`, composed from the same key texts as the node's; `:empty`
//! reads the template and record as the nodes; and inheritance comes
//! from the root, which is not touched. Marks already recorded on the
//! root or an ancestor reach the members once they are in the tree, and
//! the write that made the row ordinary marks them as any node's write.

use vapors_dom::NodeId;
use vapors_dom::instance::{Template, TemplateKind};

use crate::document::Document;
use crate::dom_impl::insert_marked::InsertMarks;
use crate::dom_keyed::instance::InstanceStyles;

/// Whether a row made ordinary takes its members' styles from its
/// instance.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seed {
    /// From its instance, where the gates allow (`Document::seeds`).
    FromInstance,
    /// Restyled as inserted nodes.
    No,
}

impl Document {
    /// What building and inserting `root`'s members marks: nothing when
    /// `seed` asks and the gates allow, so their styles come from
    /// `styles` (`Document::seed_built`); a restyle otherwise.
    pub(crate) fn seed_marks(
        &self,
        (root, template): (NodeId, &'static Template),
        styles: &InstanceStyles,
        seed: Seed,
    ) -> InsertMarks {
        if seed == Seed::No || !self.seeds(root, template, styles) {
            return InsertMarks::Restyle;
        }
        // RELAXED: a release build seeds with nothing comparing the seeded
        // styles with a fresh restyle; debug builds compare the computed
        // styles of the whole document (`InsertMarks::Seeded` narrows the
        // restyle, `restyle_check.rs`), and the seed tests compare what is
        // painted with selection off. It relies on the template view
        // answering every selector for a member as its node does (this
        // module's doc). The debug comparison covers computed styles only:
        // a seeded used style equals a restyle's because both are derived
        // the same way from the same computed styles, through the same
        // shared table (`instance_restyle_used.rs` `template_used`,
        // `restyle_used.rs` `find_used`). A release check of a sample of
        // seeded rows, or dropping the seed, would retire it.
        InsertMarks::Seeded
    }

    /// Keeps the styles of `root`'s members, `made` in template order
    /// after the root, from `styles`: the rows `seed_marks` seeded.
    pub(crate) fn seed_built(
        &mut self,
        (root, template, made): (NodeId, &'static Template, &[NodeId]),
        styles: &InstanceStyles,
    ) {
        self.seed_members((root, template, made), styles);
        #[cfg(test)]
        {
            self.instances.compact.seeded += 1;
        }
    }

    /// The gates: kept styles to add to, `root` in the document, no
    /// `:has()` or `:empty` in the sheets (an insert under them restyles
    /// everything or the parent's subtree whatever the seed), and every
    /// template element styled (none is before the row's first restyle).
    fn seeds(&self, root: NodeId, template: &Template, styles: &InstanceStyles) -> bool {
        let features = self.sheets.features;
        self.kept.is_some()
            && self.attached(root)
            && !features.has
            && !features.empty
            && styles.full(template)
    }

    /// Keeps each member element's styles from `styles` as its node's,
    /// and notes it seeded for the next restyle (`Kept::seeded`).
    fn seed_members(
        &mut self,
        (root, template, made): (NodeId, &Template, &[NodeId]),
        styles: &InstanceStyles,
    ) {
        #[cfg(not(test))]
        let _ = root;
        let kept = self.kept.as_mut().expect("seeds checked it");
        for (index, node) in template.nodes.iter().enumerate().skip(1) {
            if !matches!(node.kind, TemplateKind::Element(_)) {
                continue;
            }
            let member = made[index - 1];
            let (computed, used) = styles.parent(index);
            #[cfg(test)]
            let computed = if self.instances.compact.forge_seed {
                kept.styles.rc(root).cloned()
            } else {
                computed
            };
            kept.styles.set(member, computed.expect("seeds checked it"));
            drop(kept.used.insert(member, used.expect("seeds checked it")));
            kept.seeded.push(member);
        }
    }

    /// Counts each seeded member still in the document restyled by this
    /// restyle (`restyle_pass.rs` `restyle_marked`).
    ///
    /// Unpinned defence: no reader of `restyled_nodes` sees a seeded
    /// member differently today (a new member has no kept layout for
    /// `may_keep_layout` to refuse, and its top is in `checks.added`, which
    /// `rechecked` gathers anyway), so removing this fails no test. Nor
    /// can one while a member whose style holds a calc keeps its row from
    /// staying compact (`instance_restyle_used.rs` `member_used`): the
    /// calc handle `may_keep_layout` reads is never seeded.
    pub(crate) fn keep_seeded(&mut self) {
        let kept = self.kept.as_mut().expect("restyle sets it");
        let seeded = std::mem::take(&mut kept.seeded);
        let attached: Vec<NodeId> = seeded
            .into_iter()
            .filter(|&node| self.attached(node))
            .collect();
        let kept = self.kept.as_mut().expect("restyle sets it");
        kept.restyled_nodes.extend(attached);
    }
}

#[cfg(test)]
#[path = "instance_seed_page.rs"]
mod page;

#[cfg(test)]
#[path = "instance_seed_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "instance_seed_calc_tests.rs"]
mod calc_tests;
