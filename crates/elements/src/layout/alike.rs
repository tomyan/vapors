//! Boxes alike in one layout (entry 321). A list's rows hold the same
//! boxes over again: a status pill, a progress bar, an avatar with the
//! same initials. The first such subtree is laid out; a later one that
//! equals it takes its cached answers, its boxes' layouts and their
//! hoisted lists (`seed`), and then answers its parent from its cache.
//!
//! Why that is the answer layout would give: a box answers from its
//! subtree (each box's style, content and natural size, compared whole),
//! what it is asked (the cache's own key), whether it is in its parent's
//! block formatting context, and whether a lane above frames its rows
//! (`lane_lone.rs`). The last two are part of what is looked up. So the
//! copy leaves a box as it would be had it been asked all the first one
//! was. Asked anything else, it misses its cache and is laid out, but for
//! what the cache's key leaves out (taffy 0.15.1, `tree/cache.rs`):
//! - for a size query, the parent's height. Two boxes alike can have
//!   parents of two heights, so a subtree where any box reads its
//!   parent's height is not shared (`reads_parent_height`);
//! - the space available along an axis whose size is given. Taffy lays a
//!   box out by the given size there, so its answer is the same;
//! - for a box whose answer is stored width-free, the parent's width and
//!   the available width while the answer fits (`width_free.rs`), which
//!   its style and children decide alike for two boxes alike.
//!
//! Two text leaves are alike when their runs have one style and no
//! inline element, and each answers every way the first was asked as
//! the first does, whole output compared, baselines included
//! (`alike_text.rs`): runs of other strings that measure the same, as a
//! list's order numbers often do, share. Only the ways the first was
//! asked are compared, so a run is measured at no width layout did not
//! ask a box alike for, but unbroken for its hash in a bulk lookup
//! (`Alike::in_bulk`, `alike_hash.rs`).
//!
//! A `calc()` is held by its address, and is alike only where elements
//! share the style that holds it.
//! Floats would reach in from outside the subtree; vapors lays none out
//! (taffy's `float_layout` is off).
//!
//! What is alike is forgotten when the layout ends: nothing is kept
//! between updates. The debug build's fresh layout shares nothing
//! (`layout_check.rs`), so it checks where every copy is and its size;
//! it does not compare the asks and answers copied, which a later update
//! reads.

use rustc_hash::FxHashMap;
use taffy::{CompactLength, NodeId, Position};

use super::alike_hash::Measure;
use super::boxes::{Content, LayoutBox};
use super::tree::BoxTree;

/// The most boxes a subtree is compared with: a subtree of more is laid
/// out, and the ones in it looked up in their turn. The bound is on what
/// a lookup that finds nothing costs. A row of the bench's orders is 18.
pub(super) const MOST_BOXES: usize = 32;

/// The most subtrees of one likeness a later one is compared with: the
/// first of each likeness that differs from those before it, up to this
/// many. Subtrees whose texts are of one length and measure otherwise
/// share a likeness, as its hash leaves their strings out (`hash_box`);
/// a lookup that finds none costs a comparison with each, and past the
/// last first is laid out as if alone.
const MOST_FIRSTS: usize = 4;

/// How many subtrees one layout looks up under lanes that frame by their
/// count, all such lanes together, before their runs are hashed by
/// unbroken measure (`alike_hash.rs` `hash_box`). Each box holding
/// children asked for the first time since it was built or cleared is
/// a lookup (`unasked`), so a row laid out alone is as many lookups as
/// its boxes holding children (three in `alike_tests.rs`, fewer than the
/// 18 boxes of a row of the bench's orders), and one that shares is
/// one. A list laid out in bulk, as when hundreds of rows are shown,
/// passes it within a few rows; an edit that looks up fewer than this
/// takes no text layout that it would not have taken without sharing,
/// and past it each edited run takes one more.
const BULK_LOOKUPS: usize = 32;

/// What a subtree is looked up by: a hash of its boxes, whether its top
/// is in its parent's block formatting context, and whether it is under
/// a lane that frames by its count.
type Likeness = (u64, bool, bool);

/// The first subtrees of each likeness this layout, by their tops'
/// slots, and the slots of the two being compared, top first, in the
/// same order.
#[derive(Default)]
pub(crate) struct Alike {
    firsts: FxHashMap<Likeness, Vec<usize>>,
    ours: Vec<usize>,
    theirs: Vec<usize>,
    /// Each text leaf's unbroken measure, by slot, once taken this layout
    /// (`alike_text.rs` `unbroken`).
    measures: FxHashMap<usize, Measure>,
    /// How many subtrees under a lane that frames by its count were
    /// looked up this layout, up to past [`BULK_LOOKUPS`] (it stops
    /// counting at `u16::MAX`).
    in_lists: u16,
    /// How many boxes were given what another holds.
    pub(super) copied: usize,
    /// How many subtrees were looked up.
    pub(crate) lookups: u32,
    /// No lookups at all: a nested tree's, which holds one region's
    /// members, so a lookup there rarely finds anything (E606-R13).
    off: bool,
}

// `seed_alike` moves its `Alike` out of the tree and back on every box's
// first ask. Up to 128 bytes that is copied in line; at 144, with
// `lookups` and `off` added as words, each move was a `memcpy` call:
// 63,003 more calls and 1.8M instructions on a first layout of 33,002
// boxes (E674, Callgrind, ~/.cache/e559-arch/cg14). The narrow counts
// above keep it at 128.
const _: () = assert!(
    std::mem::size_of::<Alike>() <= 128,
    "layout/alike.rs: Alike is over 128 bytes, so seed_alike's move of it calls memcpy; narrow or move a field"
);

impl Alike {
    /// A nested tree's: it looks nothing up.
    pub(crate) fn off() -> Self {
        Self {
            off: true,
            ..Self::default()
        }
    }
}

impl Alike {
    /// Counts a lookup, and whether this layout looks subtrees up in bulk:
    /// under a lane that frames by its count (`in_list`), past
    /// [`BULK_LOOKUPS`] such lookups.
    fn in_bulk(&mut self, in_list: bool) -> bool {
        self.in_lists = self.in_lists.saturating_add(u16::from(in_list));
        in_list && usize::from(self.in_lists) > BULK_LOOKUPS
    }
}

impl BoxTree<'_> {
    /// Gives the box at `id`, about to be asked for the first time since
    /// it was built or cleared, what a box alike already answered.
    pub(super) fn seed_alike(&mut self, id: NodeId, in_block: bool) {
        let slot = usize::from(id);
        if self.alike.off
            || !self.lanes_enabled
            || !(unasked(&self.boxes[slot]) || self.region_unasked(slot))
        {
            return;
        }
        let mut alike = std::mem::take(&mut self.alike);
        if self.finds_alike(slot, in_block, &mut alike) {
            for at in 0..alike.ours.len() {
                self.seed(&alike, at);
            }
            self.note_region_copies(&alike);
            alike.copied += alike.ours.len();
        }
        self.alike = alike;
    }

    /// Whether a subtree equal to the one at `slot` was asked before it
    /// in this layout: then `alike` holds the slots of both. One equal to
    /// none of its likeness is noted as a first, up to [`MOST_FIRSTS`];
    /// past them it is laid out as if alone. The hash reads little of a
    /// box's style and no string (`hash_box`), so subtrees of one shape
    /// can lose sharing that way.
    fn finds_alike(&mut self, slot: usize, in_block: bool, alike: &mut Alike) -> bool {
        alike.lookups += 1;
        let bulk = alike.in_bulk(self.under_many > 0);
        let Alike {
            firsts,
            ours,
            theirs,
            measures,
            ..
        } = alike;
        let Some(hash) = self.subtree(slot, ours, bulk.then_some(&mut *measures)) else {
            return false;
        };
        let likeness = (hash, in_block, self.under_many > 0);
        let firsts = firsts.entry(likeness).or_default();
        for &first in firsts.iter().filter(|&&first| first != slot) {
            // `first`'s hash is not read: only its slots are
            if self.subtree(first, theirs, None).is_some() && self.answer_as(theirs, ours) {
                return true;
            }
        }
        if firsts.len() < MOST_FIRSTS && !firsts.contains(&slot) {
            firsts.push(slot);
        }
        false
    }

    /// Whether each box in `ours` answers as the one at its place in
    /// `theirs`.
    fn answer_as(&mut self, theirs: &[usize], ours: &[usize]) -> bool {
        theirs.len() == ours.len()
            && std::iter::zip(theirs, ours).all(|(&a, &b)| self.answers_as(a, b))
    }

    /// Whether the box in `ours`, its children aside, answers as the one
    /// in `theirs` whatever its parent's height, and what that one holds
    /// can be copied: no lane, whose children are laid out beside the
    /// boxes, no note of a baseline row, no region root, whose evaluator
    /// keeps a record a copy would not make (E559 P2), and no more asks
    /// than it records. Contents are compared last: a text's comparison measures.
    fn answers_as(&mut self, theirs: usize, ours: usize) -> bool {
        self.reads_alike(theirs, ours) && self.same_content(theirs, ours)
    }

    /// Whether all of `answers_as` but the contents holds.
    fn reads_alike(&self, theirs: usize, ours: usize) -> bool {
        let (a, b) = (&self.boxes[theirs], &self.boxes[ours]);
        a.children.len() == b.children.len()
            && super::shared_style::same(&a.style, &b.style)
            && !reads_parent_height(&a.style)
            && a.natural == b.natural
            && a.fixed_text == b.fixed_text
            && !(a.asked_overflowed || a.baseline_row_site || b.baseline_row_site)
            && !(self.holds_lane(theirs) || self.holds_lane(ours))
            && a.region == b.region
            && self.hoists_its_own(a)
    }

    /// Tells the evaluator of each region root in ours that took the
    /// answers of the one at its place in theirs (`region_reuse.rs`).
    fn note_region_copies(&mut self, alike: &Alike) {
        for (&theirs, &ours) in std::iter::zip(&alike.theirs, &alike.ours) {
            if !self.boxes[ours].region {
                continue;
            }
            let (Content::Element(a), Content::Element(b)) =
                (&self.boxes[theirs].content, &self.boxes[ours].content)
            else {
                unreachable!("region boxes are elements'");
            };
            let (a, b) = (*a, *b);
            if let Some(eval) = self.regions.as_deref_mut() {
                eval.copied(a, (b, ours));
            }
        }
    }

    fn holds_lane(&self, slot: usize) -> bool {
        self.lanes.block.contains_key(&slot) || self.lanes.flex.contains_key(&slot)
    }

    /// Whether every out-of-flow child of `node` is hoisted by `node`.
    /// One hoisted further up is named, by slot, in the answers of the
    /// boxes it bubbled through, and those name the first subtree's box.
    fn hoists_its_own(&self, node: &LayoutBox) -> bool {
        node.children.iter().all(|child| {
            let position = self.boxes[*child].style.position;
            !matches!(position, Position::Absolute | Position::Fixed)
                || node.hoisted.contains(child)
        })
    }

    /// Copies what the box `at` in the first subtree holds to the box
    /// `at` in ours, and notes it laid out: placement places it and
    /// chains its children to it as it does for one Taffy laid out.
    fn seed(&mut self, alike: &Alike, at: usize) {
        let source = &self.boxes[alike.theirs[at]];
        let (cache, layout) = (source.cache.clone(), source.layout);
        let width_free_answers = source.width_free_answers.clone();
        let asked = source.asked.clone();
        let hoisted: Vec<usize> = source
            .hoisted
            .iter()
            .map(|slot| alike.in_ours(*slot))
            .collect();
        let slot = alike.ours[at];
        self.written.laid_out.push(slot);
        let target = &mut self.boxes[slot];
        (target.cache, target.layout) = (cache, layout);
        target.width_free_answers = width_free_answers;
        (target.asked, target.hoisted) = (asked, hoisted);
        if !target.children.is_empty() {
            self.written.hoisting.push(slot);
        }
    }
}

impl Alike {
    /// The box of ours where the first subtree has `theirs`.
    fn in_ours(&self, theirs: usize) -> usize {
        let at = self.theirs.iter().position(|slot| *slot == theirs);
        let at = at.unwrap_or_else(|| {
            panic!(
                "the box in slot {theirs} is hoisted in the subtree at slot {} and is not in it: \
                 `hoists_its_own` (layout/alike.rs) must refuse such a subtree; \
                 `cargo test -p vapors-elements alike` reproduces it",
                self.theirs[0]
            )
        });
        self.ours[at]
    }
}

/// Whether `node` holds children and no answer: a leaf's answer is
/// its text's, which the text cache shares already.
impl BoxTree<'_> {
    /// Whether the box at `slot` is a region root not yet asked, which
    /// is looked up though a leaf while records may be reused: its
    /// evaluation is a subtree's layout (`region_reuse.rs`).
    fn region_unasked(&self, slot: usize) -> bool {
        let node = &self.boxes[slot];
        node.region
            && self
                .regions
                .as_deref()
                .is_some_and(crate::layout::region_eval::RegionEval::reuses)
            && node.asked.is_empty()
            && !node.asked_overflowed
            && node.cache.is_empty()
    }
}

fn unasked(node: &LayoutBox) -> bool {
    !node.children.is_empty()
        && node.asked.is_empty()
        && !node.asked_overflowed
        && node.cache.is_empty()
}

/// Whether a box of `style` may answer by its parent's height: any height
/// of its own that is neither a length nor `auto`, so a percentage, a
/// `calc()` with one, or a keyword.
fn reads_parent_height(style: &taffy::Style) -> bool {
    [
        style.size.height.into_raw(),
        style.min_size.height.into_raw(),
        style.max_size.height.into_raw(),
    ]
    .iter()
    .any(|height| !(height.is_auto() || height.tag() == CompactLength::LENGTH_TAG))
}

#[cfg(test)]
#[path = "alike_tests.rs"]
mod tests;
