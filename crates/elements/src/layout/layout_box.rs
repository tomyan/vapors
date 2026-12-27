//! A box: what it is, its Taffy style and children, and what layout and
//! paint keep on it.

use std::rc::Rc;

use taffy::{Cache, Layout, Style};
use vapors_dom::NodeId;

use super::asked::Asks;
use super::inline::InlineRun;
use super::paint_extras::PaintExtras;
use super::width_free_answers::WidthFreeAnswers;

/// What a box is.
#[derive(PartialEq)]
pub(crate) enum Content {
    /// An element's box; its children are boxes too.
    Element(NodeId),
    /// An anonymous box holding an inline run.
    Text(InlineRun),
    /// A slot whose box is gone (`slots`); no box's child.
    Vacant,
}

/// The most bytes a box takes on a 64-bit target (736 by `size_of`
/// at 3f80ec7c, its style an `Rc`); the size comments in `slots.rs`, `slots_subtree.rs` and
/// `slots_capacity_tests.rs` give this number. A field that grows the
/// box past it fails to compile here: raise it and those comments together.
#[cfg(target_pointer_width = "64")]
const MAX_BOX_BYTES: usize = 736;
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<LayoutBox>() <= MAX_BOX_BYTES);

#[allow(clippy::struct_excessive_bools)] // independent facts about one box, each read by paint
/// One box: its content, Taffy style, children, and Taffy's results.
pub(crate) struct LayoutBox {
    pub(crate) content: Content,
    /// Shared with the element's used style, and so with every box
    /// styled alike; a box that changes it holds its own copy.
    pub(crate) style: Rc<Style>,
    pub(crate) children: Vec<usize>,
    pub(crate) cache: Cache,
    pub(crate) layout: Layout,
    /// The distinct ways Taffy asked this box for its layout since its
    /// cache was last cleared, the ones its parent's cached layouts
    /// rest on: what a rebuilt box in its slot is asked in isolation
    /// (`isolated.rs`). Lent with the cache.
    pub(crate) asked: Asks,
    /// Whether the box was asked more ways than it records
    /// (`tree_cache.rs` `ASKED_LIMIT`): `asked` is empty and stays so
    /// until the cache is cleared, and a rebuilt box in its slot is
    /// not compared.
    pub(crate) asked_overflowed: bool,
    /// The out-of-flow (absolute and fixed) boxes this box is the
    /// containing block of, as Taffy hoists them; their layouts are
    /// relative to this box.
    pub(crate) hoisted: Vec<usize>,
    /// The natural size of the image an `img` shows, CSS px; a kept
    /// layout is lent only to a box with the same.
    pub(crate) natural: Option<[f32; 2]>,
    /// What paint reads from an image, svg, surface or form control's
    /// box; absent on every other box (`paint_extras.rs`).
    pub(crate) extras: Option<Box<PaintExtras>>,
    /// Whether the box was kept from the last update rather than built
    /// in this one: only a kept box's kept paint may stay in place
    /// (`kept_box.rs`).
    pub(crate) kept: bool,
    pub(crate) fixed_text: bool,
    /// Whether the box's style lets its answers be kept across a change
    /// of its parent's width (`width_free.rs` `eligible`).
    pub(crate) width_free: bool,
    /// The answers stored under the width-free key (one final layout and
    /// a few sizes, `width_free_answers.rs`), beside `cache`,
    /// which holds every answer under its exact key as without them
    /// (Taffy's cache keeps one final layout, so the two cannot share
    /// it): made when `tree_width_free.rs` stores the first, which only it
    /// decides, dropped with `cache` and by a final layout stored
    /// without them, and copied with `cache`. `isolated.rs`
    /// reads a replaced box's old answers from both.
    pub(crate) width_free_answers: Option<Box<WidthFreeAnswers>>,
    /// Whether the last cache probe was answered width-free: the input
    /// is then new since the cache was cleared, and `tree.rs` records it
    /// in `asked` as for a miss, so `isolated.rs` replays it.
    pub(crate) width_free_hit: bool,
    pub(super) baseline_row_site: bool,
    /// Whether an answer since the last cache clear skipped the label subtrees.
    pub(super) baseline_row_reused: bool,
    pub(super) baseline_row: Option<Box<super::baseline_row::Proof>>,
    /// A region's root: a leaf whose members' boxes are built and laid
    /// out by the region evaluator on each layout (`region_eval.rs`).
    pub(crate) region: bool,
}

impl LayoutBox {
    pub(crate) fn new(content: Content, style: Rc<Style>) -> Self {
        Self {
            content,
            style,
            children: Vec::new(),
            cache: Cache::new(),
            layout: Layout::with_order(0),
            asked: Asks::default(),
            asked_overflowed: false,
            hoisted: Vec::new(),
            natural: None,
            extras: None,
            kept: false,
            fixed_text: false,
            width_free: false,
            width_free_answers: None,
            width_free_hit: false,
            baseline_row_site: false,
            baseline_row_reused: false,
            baseline_row: None,
            region: false,
        }
    }

    /// Drops every answer the box holds, under exact and width-free keys.
    pub(crate) fn clear_answers(&mut self) {
        self.cache.clear();
        self.width_free_answers = None;
    }

    /// The element of the box in `slot`, this box; none for a text box.
    /// Panics on a vacant slot, which no walk from the root reaches.
    pub(crate) fn element_in(&self, slot: usize) -> Option<NodeId> {
        match self.content {
            Content::Element(node) => Some(node),
            Content::Text(_) => None,
            Content::Vacant => unreachable!("slot {slot} is vacant, and no box's child"),
        }
    }

    /// What a vacant slot holds.
    pub(crate) fn vacant() -> Self {
        Self::new(Content::Vacant, super::shared_style::default_style())
    }

    /// Whether this is what a vacant slot holds.
    pub(crate) fn is_vacant(&self) -> bool {
        matches!(self.content, Content::Vacant)
    }

    /// A box showing an image of `natural` size (CSS px), when it has
    /// one: a replaced box, which Taffy does not stretch, measured from its
    /// natural size and its limits (`replaced::size`). A checkbox has a
    /// natural size too but is not replaced: as a flex item it stretches
    /// across the line, as Chromium lays one out (`fixtures/checkbox`).
    pub(crate) fn replaced(
        content: Content,
        mut style: Rc<Style>,
        natural: Option<[f32; 2]>,
        stretches: bool,
    ) -> Self {
        if natural.is_some() && !stretches {
            Rc::make_mut(&mut style).item_is_replaced = true;
        }
        let mut replaced = Self::new(content, style);
        replaced.natural = natural;
        replaced
    }
}
