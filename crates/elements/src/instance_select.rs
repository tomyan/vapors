//! Production selection of compact rows: the `pub(crate)`
//! switch, on by default, and the counters every build keeps of what
//! selection did.
//!
//! The clauses a row must meet to stay compact, named E1 to E9 where
//! they are coded:
//! - E1: every template element's tag is in [`COMPACT_TAGS`], judged at
//!   mount (`instance_mount_compact.rs`);
//! - E2: not used;
//! - E3: the root neither clips nor scrolls;
//! - E4: the root has no rounded corner;
//! - E5: each displayed template element passes `template_member`: no
//!   stacking context, an auto layer only under a positioned root, no
//!   clip or scroll, and its decoration clauses;
//! - E6: the root, and each template element the walk reaches (one
//!   not under a `display: none` element), has a used style; until each
//!   has one the row is not judged and stays compact;
//! - E7: no displayed template element is inline;
//! - E8: no template element's style is refused by the instance-risk
//!   judge (`style/instance_risks.rs`), for example a rule reading
//!   `:hover` on a member;
//! - E9: no template literal or record hole holds right-to-left text,
//!   judged at mount.
//!
//! E3 to E7 are the verdict the style pass and layout share
//! (`layout/region_style.rs` `node_free_verdict`); E8 is judged in the
//! style pass.

use vapors_dom::NodeId;

use crate::document::Document;
use crate::error::ElementError;
use crate::layout::region::Refused;
use crate::layout::region::guard_style::{Verdict, node_free_verdict};

/// The tags a compact row's template elements may have (E1): the
/// compiler judge's plain tags (`instance_judge.rs` `PLAIN_TAGS`), held
/// equal by `mount_tests`.
pub(crate) const COMPACT_TAGS: [&str; 10] = [
    "div", "span", "p", "b", "i", "em", "strong", "small", "code", "s",
];

/// Production selection's state on a document's instances.
#[derive(Debug, Default)]
pub(crate) struct Compact {
    /// Whether selection is on: on by default (`Instances::default`).
    pub(crate) select: bool,
    /// Set by the first compact mount and never cleared: until then no
    /// root is compact, so the mutation and restyle paths skip their
    /// compact lookups, as the builds without the machinery did.
    pub(crate) mounted_any: bool,
    pub(crate) counts: CompactCounts,
    /// Compact roots the style pass refused this update, made ordinary
    /// after it (`restyle_refused.rs`).
    pub(crate) refused_roots: Vec<RefusedRoot>,
    /// Each template's E1 and literal E9 verdict, by its address
    /// (`instance_mount_compact.rs`).
    pub(crate) templates: rustc_hash::FxHashMap<usize, bool>,
    /// A failure the tests inject, to reach the paths that clear
    /// `refused_roots` (`instance_round_tests.rs`).
    #[cfg(test)]
    pub(crate) fail: Option<FailAt>,
    /// The materialise rounds the last update with refused rows ran
    /// (`restyle_refused.rs`).
    #[cfg(test)]
    pub(crate) rounds: usize,
    /// The rows made ordinary with their members' styles taken from
    /// their instance (`instance_seed.rs`).
    #[cfg(test)]
    pub(crate) seeded: usize,
    /// Makes the seed give each member its root's style, for the test
    /// that the debug fresh restyle catches a wrong seed.
    #[cfg(test)]
    pub(crate) forge_seed: bool,
}

/// The style pass's verdict on a compact row (`compact_admits`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Admits {
    Yes,
    No,
    /// A root or member with no used style: not judged (the update
    /// reports the refused style), neither admitted nor refused.
    Unjudged,
}

/// A compact root the style pass refused.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RefusedRoot {
    pub(crate) root: NodeId,
    /// Whether an earlier restyle styled it compact: its refusal is then
    /// an invalidation, counted apart from a first refusal.
    pub(crate) later: bool,
}

/// Where an injected failure fails the update.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum FailAt {
    /// The first round, once a refused root is recorded.
    Restyle,
    /// The bounded round, with a root recorded.
    Round,
}

/// The error an injected failure returns.
#[cfg(test)]
pub(crate) fn injected(at: FailAt) -> crate::error::ElementError {
    crate::error::ElementError::Refused(format!(
        "a failure injected at {at:?} (instance_round_tests.rs)"
    ))
}

/// What selection did since the document was created, `live` aside:
/// which template rows mounted compact and which were sent ordinary.
/// Read by [`Document::compact_counts`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompactCounts {
    /// Template instances mounted, compact or not.
    pub instances: usize,
    /// Instances mounted compact.
    pub mounted: usize,
    /// Instances mounted ordinary with selection or the proof mode on:
    /// their template's tags (E1) or texts (E9) refuse it, or an
    /// accessibility mirror is attached, a refusal for the whole document.
    /// With either mode on, `mounted + refused_mount == instances`.
    pub refused_mount: usize,
    /// Compact rows materialised at their first restyle, refused by the
    /// verdict (E3 to E8).
    pub refused_style: usize,
    /// Compact rows materialised at a later restyle, refused by the
    /// verdict after it admitted them.
    pub invalidated: usize,
    /// Compact rows materialised by a mutation or the accessibility
    /// mirror.
    pub materialised_by_mutation: usize,
    /// Compact rows refused by layout after the style pass admitted
    /// them, made ordinary and their update refused (`update_late.rs`):
    /// never expected, since both ask the same verdict.
    pub late_refusals: usize,
    /// Compact roots now in the document.
    pub live: usize,
}

impl Document {
    /// Turns selection on or off for later mounts (tests: a page mounted
    /// both ways is compared).
    #[cfg(test)]
    pub(crate) fn select_compact(&mut self, on: bool) {
        self.instances.compact.select = on;
    }

    /// Compact rows for a test that holds in both modes: the
    /// proof mode in builds with `e712-node-free`, selection otherwise;
    /// with `on` off, rows of nodes in both (selection, on by default,
    /// turned off).
    #[cfg(test)]
    pub(crate) fn compact_for_tests(&mut self, on: bool) {
        #[cfg(feature = "e712-node-free")]
        {
            self.set_node_free_proof(on);
            self.select_compact(false);
        }
        #[cfg(not(feature = "e712-node-free"))]
        self.select_compact(on);
    }

    /// Whether any instance has mounted compact in this document.
    pub(crate) fn compact_mounted(&self) -> bool {
        self.instances.compact.mounted_any
    }

    /// Whether `node` is the root of a node-free instance.
    pub(crate) fn is_node_free(&self, node: NodeId) -> bool {
        if !self.compact_mounted() {
            return false;
        }
        let element = self.arena.get(node, "is_node_free").element();
        element
            .and_then(|e| e.instance.as_ref())
            .is_some_and(|i| i.is_node_free())
    }

    /// Notes the style pass's verdict on the compact instance at `root`;
    /// whether an earlier one admitted it.
    pub(crate) fn note_compact_verdict(&mut self, root: NodeId, admitted: bool) -> bool {
        let element = self.element_mut(root, "note_compact_verdict");
        let instance = element.instance.as_mut();
        let instance = instance.expect("a compact root (restyle_pass.rs restyle_compact)");
        instance.note_admitted(admitted)
    }

    /// The node-free roots in document order.
    pub(crate) fn compact_root_ids(&self) -> Vec<NodeId> {
        let elements = crate::check::elements(&self.arena, self.body());
        elements
            .into_iter()
            .filter(|&node| self.is_node_free(node))
            .collect()
    }

    /// What selection did since the document was created, with `live`
    /// counted now by a walk of the document's elements: the diagnostic
    /// tests and benchmarks read to say which rows stay compact.
    #[must_use]
    pub fn compact_counts(&self) -> CompactCounts {
        CompactCounts {
            live: self.compact_root_ids().len(),
            ..self.instances.compact.counts
        }
    }

    /// Whether the proof mode is on: every instance compact, with
    /// no fallback; the style pass refuses a row the verdict refuses
    /// (`proof_refusal`).
    pub(crate) fn proof_mode(&self) -> bool {
        self.instances.node_free
    }

    /// Whether the mount takes the compact branch: the proof mode or
    /// selection, while no accessibility mirror reads descendants as
    /// nodes.
    pub(crate) fn mounts_compact(&self) -> bool {
        (self.instances.node_free || self.instances.compact.select) && self.ax.owner.none().is_ok()
    }

    /// The verdict layout asks too (`layout/region_style.rs`
    /// `node_free_verdict`) on `root`, compact and restyled.
    pub(crate) fn compact_admits(&self, root: NodeId) -> Admits {
        match self.compact_verdict(root) {
            Ok(Verdict::Admitted) => Admits::Yes,
            Ok(Verdict::Unstyled) => Admits::Unjudged,
            Err(_) => Admits::No,
        }
    }

    /// The proof mode's answer for `root`: it mounts every row compact
    /// and has no ordinary fallback, so a row the verdict refuses fails
    /// the update, as layout would refuse it (`region_build.rs`
    /// `node_free_root`).
    pub(crate) fn proof_refusal(&self, root: NodeId) -> Result<(), ElementError> {
        let Err(why) = self.compact_verdict(root) else {
            return Ok(());
        };
        Err(ElementError::Refused(format!(
            "the node-free instance at {root:?} is refused as a region ({why:?}); the proof mode \
             mounts every row compact and lays none out node by node; fix: drop the style the region \
             refuses, or turn the proof mode off (set_node_free_proof)"
        )))
    }

    fn compact_verdict(&self, root: NodeId) -> Result<Verdict, Refused> {
        let used = self.kept.as_ref().and_then(|kept| kept.used.get(&root));
        let element = self.arena.get(root, "compact_admits").element();
        let instance = element.and_then(|e| e.instance.as_deref());
        let instance = instance.expect("a compact root holds its instance");
        node_free_verdict(root, used.map(|used| &**used), instance)
    }
}

#[cfg(test)]
#[path = "instance_mount_page.rs"]
mod mount_page;

#[cfg(test)]
#[path = "instance_mount_tests.rs"]
mod mount_tests;

#[cfg(all(test, feature = "e712-node-free"))]
#[path = "instance_mount_proof_tests.rs"]
mod mount_proof_tests;

#[cfg(test)]
#[path = "instance_mount_errors_tests.rs"]
mod mount_errors_tests;

#[cfg(test)]
#[path = "instance_mount_order_tests.rs"]
mod mount_order_tests;
