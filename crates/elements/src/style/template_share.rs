//! Node-free instances' template elements' styles by their inputs:
//! a template element styled from the inputs of one already styled takes
//! that element's computed and used styles, where it used to compose its
//! attributes and look itself up in both share tables again.
//!
//! The inputs are the template and the element's index in it, its
//! parent's computed and used styles by address, the scale, and the
//! toggles and bound values of the element's own record slots, compared
//! in full on every lookup: a hash only chooses the bucket. Only an
//! instance whose template's elements all take the share table's style
//! is looked up (`instance_restyle_share.rs`), so each element's
//! computed style is a function of its share key: its key, which the
//! template and index fix, its parent's style, its toggled classes and
//! bound declarations, which its slots fix, and its key's literal
//! attributes; its used style is a function of that, its parent's used
//! style and the scale. A parent's address stands for every ancestor's
//! inputs as in the share table (`share.rs`).
//!
//! Every style here is held weakly: a weak reference keeps the
//! allocation, so no address it names is reused while the entry lives,
//! and keeps no style alive. `sweep` drops each entry one of whose
//! styles has gone, so an entry lives no longer than the rows holding
//! its styles and the share tables' entries for them.

use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

use rustc_hash::{FxHashMap, FxHasher};
use vapors_dom::BoundValue;
use vapors_dom::instance::{Record, Template, TemplateElement};

use super::{Counted, Used};

/// What one template element is styled from, read in place.
#[derive(Clone, Copy)]
pub(crate) struct ElementInputs<'a> {
    pub(crate) template: &'static Template,
    pub(crate) index: u16,
    pub(crate) element: &'static TemplateElement,
    pub(crate) parent: (Option<&'a Rc<Counted>>, Option<&'a Rc<Used>>),
    /// The viewport's scale. Its width and height are not inputs: a
    /// kept style set outlives a size change only when no style read the
    /// size (`restyle_pass.rs`), as the share tables assume. A scale
    /// change starts a fresh set too; the scale is compared all the same
    /// because the used style reads it.
    pub(crate) scale: f32,
    pub(crate) record: &'a Record,
}

/// [`ElementInputs`] owned, the parent's styles held weakly.
struct Owned {
    at: (usize, u16),
    parent: (Option<Weak<Counted>>, Option<Weak<Used>>),
    scale: u32,
    toggles: u64,
    bound: Box<[(u8, u32)]>,
}

/// An element's styles, held weakly.
struct Styled {
    computed: Weak<Counted>,
    used: Weak<Used>,
}

impl ElementInputs<'_> {
    fn hash(&self) -> u64 {
        let mut hasher = FxHasher::default();
        (self.at(), self.parent_addresses()).hash(&mut hasher);
        (self.scale.to_bits(), self.toggles()).hash(&mut hasher);
        self.bound().for_each(|bits| bits.hash(&mut hasher));
        hasher.finish()
    }

    /// Whether `owned` was made from these inputs: every field equal,
    /// styles by address, numbers by bits.
    fn is(&self, owned: &Owned) -> bool {
        let parent = (
            owned.parent.0.as_ref().map(Weak::as_ptr),
            owned.parent.1.as_ref().map(Weak::as_ptr),
        );
        self.at() == owned.at
            && self.parent_addresses()
                == (parent.0.map(|p| p as usize), parent.1.map(|p| p as usize))
            && self.scale.to_bits() == owned.scale
            && self.toggles() == owned.toggles
            && self.bound().eq(owned.bound.iter().copied())
    }

    fn at(&self) -> (usize, u16) {
        (std::ptr::from_ref(self.template) as usize, self.index)
    }

    fn parent_addresses(&self) -> (Option<usize>, Option<usize>) {
        let computed = self.parent.0.map(|p| Rc::as_ptr(p) as usize);
        (computed, self.parent.1.map(|p| Rc::as_ptr(p) as usize))
    }

    /// The element's own toggles, the first slot lowest.
    fn toggles(&self) -> u64 {
        let slots = self.element.toggles.iter().enumerate();
        slots.fold(0, |bits, (at, &(_, slot))| {
            bits | u64::from(self.record.toggle(slot)) << at
        })
    }

    fn bound(&self) -> impl Iterator<Item = (u8, u32)> + '_ {
        let slots = self.element.bound.iter();
        slots.map(|&(_, slot)| bound_bits(self.record.bound(slot)))
    }

    fn owned(&self) -> Owned {
        Owned {
            at: self.at(),
            parent: (
                self.parent.0.map(Rc::downgrade),
                self.parent.1.map(Rc::downgrade),
            ),
            scale: self.scale.to_bits(),
            toggles: self.toggles(),
            bound: self.bound().collect(),
        }
    }
}

/// A bound value as bits: equal bits make equal declarations.
fn bound_bits(value: BoundValue) -> (u8, u32) {
    match value {
        BoundValue::Length(px) => (0, px.to_bits()),
        BoundValue::Color(c) => (1, u32::from_be_bytes([c.r, c.g, c.b, c.a])),
    }
}

/// What was decided for a template's instances
/// (`instance_restyle_share.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decided {
    /// Each element is styled one by one.
    Alone,
    /// Elements take kept styles; whether the instances are interactive.
    Shares { interactive: bool },
}

impl Decided {
    /// Whether the instances are interactive, when they share.
    pub(crate) fn sharing(self) -> Option<bool> {
        match self {
            Self::Alone => None,
            Self::Shares { interactive } => Some(interactive),
        }
    }
}

/// The template elements' styles of one `Kept`, and which templates'
/// instances may take them under its sheets.
#[derive(Default)]
pub(crate) struct TemplateShare {
    by_hash: FxHashMap<u64, Vec<(Owned, Styled)>>,
    /// By template address: whether its instances may take kept styles,
    /// and whether they are interactive (`instance_restyle_share.rs`).
    decided: FxHashMap<usize, Decided>,
}

impl TemplateShare {
    /// The styles kept for `inputs`, while both live.
    pub(crate) fn get(&self, inputs: &ElementInputs<'_>) -> Option<(Rc<Counted>, Rc<Used>)> {
        let held = self.by_hash.get(&inputs.hash())?;
        let (_, styled) = held.iter().find(|(owned, _)| inputs.is(owned))?;
        Some((styled.computed.upgrade()?, styled.used.upgrade()?))
    }

    /// Keeps `computed` and `used` for `inputs`.
    pub(crate) fn insert(
        &mut self,
        inputs: &ElementInputs<'_>,
        computed: &Rc<Counted>,
        used: &Rc<Used>,
    ) {
        let held = self.by_hash.entry(inputs.hash()).or_default();
        held.retain(|(owned, _)| !inputs.is(owned));
        let styled = Styled {
            computed: Rc::downgrade(computed),
            used: Rc::downgrade(used),
        };
        held.push((inputs.owned(), styled));
    }

    /// What was decided for the template at `address`, if anything.
    pub(crate) fn decision(&self, address: usize) -> Option<Decided> {
        self.decided.get(&address).copied()
    }

    /// Records what was decided for the template at `address`.
    pub(crate) fn decide(&mut self, address: usize, decided: Decided) {
        self.decided.insert(address, decided);
    }

    /// Drops every entry one of whose styles, or its parent's, has gone;
    /// whether any was dropped.
    pub(crate) fn sweep(&mut self) -> bool {
        let mut dropped = false;
        self.by_hash.retain(|_, held| {
            let before = held.len();
            held.retain(live);
            dropped |= held.len() != before;
            !held.is_empty()
        });
        dropped
    }

    /// Whether every entry's styles, and its parent's, still live.
    pub(crate) fn all_live(&self) -> bool {
        self.by_hash.values().flatten().all(live)
    }

    /// Drops every entry and decision: a key was refused.
    pub(crate) fn clear(&mut self) {
        self.by_hash.clear();
        self.decided.clear();
    }

    /// The entries kept.
    #[cfg(any(test, feature = "e712-node-free"))]
    pub(crate) fn len(&self) -> usize {
        self.by_hash.values().map(Vec::len).sum()
    }
}

/// Whether an entry's styles, and its parent's, still live.
fn live((owned, styled): &(Owned, Styled)) -> bool {
    let parent = owned.parent.0.as_ref().is_none_or(|p| p.strong_count() > 0)
        && owned.parent.1.as_ref().is_none_or(|p| p.strong_count() > 0);
    parent && styled.computed.strong_count() > 0 && styled.used.strong_count() > 0
}

#[cfg(all(test, feature = "e712-diag"))]
impl TemplateShare {
    /// Keeps an entry whose styles have gone, as no sweep would leave:
    /// for the debug assertion's test.
    #[cfg(debug_assertions)]
    pub(crate) fn insert_dead(&mut self) {
        let owned = Owned {
            at: (0, 0),
            parent: (None, None),
            scale: 0,
            toggles: 0,
            bound: Box::new([]),
        };
        let styled = Styled {
            computed: Weak::new(),
            used: Weak::new(),
        };
        self.by_hash.entry(0).or_default().push((owned, styled));
    }

    /// The used styles kept for template element `index`, held weakly.
    pub(crate) fn used_of(&self, index: u16) -> Vec<Weak<Used>> {
        let held = self.by_hash.values().flatten();
        let of = held.filter(|(owned, _)| owned.at.1 == index);
        of.map(|(_, styled)| styled.used.clone()).collect()
    }
}

#[cfg(test)]
#[path = "template_share_tests.rs"]
mod tests;
