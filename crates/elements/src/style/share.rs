//! The share table (analysis PR 2): one computed style per share key,
//! taken by every keyed element whose key, parent style, states,
//! toggled classes and selected attributes are equal. The parent is
//! identified by the address of its kept style, which the entry pins so
//! the address cannot be reused while the entry lives; a keyed
//! shareable parent's address stands for its own share key, so the
//! chain encodes every ancestor's inputs up to the nearest unkeyed
//! element, which is then the same node.

use std::collections::HashMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::Sheets;
use super::share_key::{Keyed, ShareKey, ShareKeyRef};
use super::styles::Counted;

struct Entry {
    style: Rc<Counted>,
    /// Pinned so `ShareKey::parent` stays this parent's address.
    _parent: Option<Rc<Counted>>,
}

#[cfg(test)]
impl Shared {
    /// The shared computed and used styles kept.
    pub(crate) fn kept_counts(&self) -> (usize, usize) {
        (self.entries.len(), self.used.len())
    }
}

/// The shared styles of one `Kept`, and which keys may share at all
/// under the sheets it was made for.
#[derive(Default)]
pub(crate) struct Shared {
    entries: Keyed<Entry>,
    /// By key address: whether no candidate rule of the key reads
    /// siblings or descendants (`restyle_share`).
    pub(crate) shareable: FxHashMap<usize, bool>,
    /// The used styles of shared computed styles, cleared with them.
    pub(crate) used: super::SharedUsed,
    /// The (key, states, toggles, selected attributes) whose first element
    /// was verified against the full cascade (`restyle_compiled`); the
    /// share keys' `parent` is 0.
    pub(crate) verified: Keyed<()>,
    /// By key address: its compiled winners as this cascade's rules, or
    /// why they were refused (`restyle_compiled`).
    pub(crate) compiled: HashMap<usize, Result<crate::restyle_compiled::CompiledKey, String>>,
    /// Node-free instances' template elements' styles by their inputs,
    /// held weakly (`template_share.rs`).
    pub(crate) templates: super::TemplateShare,
    /// The last sweep dropped nothing and no holder of a kept style has
    /// been released since: a quiet update's sweep would drop nothing.
    /// Every update with work releases holders after its sweep (layout
    /// and paint replace row records, regions and the last paint), and
    /// so does a reclaim, so both unsettle it.
    settled: bool,
    /// The sweeps run, for tests.
    #[cfg(test)]
    pub(crate) sweeps: usize,
    /// The template table's sweeps run, for tests.
    #[cfg(test)]
    pub(crate) template_sweeps: usize,
}

impl Shared {
    /// The style kept for `key`, if any.
    pub(crate) fn take(&self, key: &ShareKeyRef<'_>) -> Option<Rc<Counted>> {
        self.entries.get(key).map(|entry| Rc::clone(&entry.style))
    }

    /// [`Shared::take`] for a compact row's elements, which keeps `take`
    /// to the node restyle's one caller (`restyle_share.rs`).
    pub(crate) fn take_compact(&self, key: &ShareKeyRef<'_>) -> Option<Rc<Counted>> {
        self.entries.get(key).map(|entry| Rc::clone(&entry.style))
    }

    /// Keeps `style` for `key`, pinning `parent`.
    pub(crate) fn insert(
        &mut self,
        key: ShareKey,
        style: Rc<Counted>,
        parent: Option<Rc<Counted>>,
    ) {
        let entry = Entry {
            style,
            _parent: parent,
        };
        self.entries.insert(key, entry);
    }

    /// The node-free instances' template styles kept.
    #[cfg(feature = "e712-node-free")]
    pub(crate) fn templates_len(&self) -> usize {
        self.templates.len()
    }

    /// Drops every entry no element holds any more, used styles first:
    /// a used style's entry pins its computed style. Settled when it
    /// dropped nothing: an entry dropped releases the parent style it
    /// pinned, for the next sweep.
    ///
    /// The template table, last (its entries hold their styles weakly),
    /// is swept when `quiet` is off or the tables before it dropped an
    /// entry: those tables hold every style a template entry names, so
    /// only their drops, or a restyle, which sweeps with `quiet` off,
    /// can leave one dead (`template_owed`).
    fn sweep(&mut self, quiet: bool) {
        #[cfg(test)]
        {
            self.sweeps += 1;
        }
        let used = self.used.sweep();
        let entries = self
            .entries
            .retain(|entry| Rc::strong_count(&entry.style) > 1);
        let templates = self.template_owed(quiet, used || entries) && self.sweep_templates();
        self.settled = !(used || entries || templates);
    }

    /// Whether the template table needs a sweep: always unless `quiet`;
    /// in a quiet sweep, only when the tables before it `dropped` an entry.
    fn template_owed(&self, quiet: bool, dropped: bool) -> bool {
        if !quiet || dropped {
            return true;
        }
        // RELAXED: the skip rests on every template entry's four styles
        // (its own and its parent's computed and used) being held by an
        // entry of `used` or `entries`: template entries are made only
        // for templates whose every member key shares
        // (`instance_restyle_share.rs` `decide_template`), and those
        // tables lose entries only to a sweep, which reports it, or in a
        // restyle, which ends with a full sweep. This assertion checks it
        // only where the skip runs, which in a debug build is a test
        // that forces the quiet shortcut (`update_quiet.rs`), as debug
        // quiet updates otherwise take the full path; release checks
        // nothing. A missed drop only keeps memory: an entry's `Weak`
        // keeps its style's allocation, so its address is not reused and
        // no entry can match a different style. A release check, sampled,
        // or holder counts on template entries would retire this.
        debug_assert!(
            self.templates.all_live(),
            "a quiet sweep skipped the template table, which held an entry whose styles had gone; style/share.rs template_owed; reproduce: cargo nextest run -p vapors-elements --features e712-diag sweep_tests"
        );
        false
    }

    fn sweep_templates(&mut self) -> bool {
        #[cfg(test)]
        {
            self.template_sweeps += 1;
        }
        self.templates.sweep()
    }

    /// The quiet update's sweep: skipped while settled.
    pub(crate) fn sweep_if_owed(&mut self) {
        if !self.settled {
            self.sweep(true);
        }
    }

    /// An update with work's sweep, in its restyle: layout and paint,
    /// after it, release row records, regions and the last paint, so the
    /// next quiet update sweeps whatever this one dropped.
    pub(crate) fn sweep_before_layout(&mut self) {
        self.sweep(false);
        self.unsettle();
    }

    /// A holder of a kept style may have been released: the next quiet
    /// update sweeps.
    pub(crate) fn unsettle(&mut self) {
        self.settled = false;
    }
}

/// What the share path asks the sheets.
impl Sheets {
    /// The rules any element of a template key can match
    /// (`Cascade::rules_for_key`).
    pub(crate) fn rules_for_key(
        &self,
        tag: &str,
        classes: &[&str],
    ) -> impl Iterator<Item = &vapors_css::ast::Rule> {
        self.cascade.rules_for_key(tag, classes)
    }

    /// Every attribute name a selector of any sheet reads.
    pub(crate) fn selected_attributes(&self) -> &std::collections::BTreeSet<String> {
        self.cascade.selected_attributes()
    }
}
