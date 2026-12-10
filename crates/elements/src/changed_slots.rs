//! The slots an update changed since the last paint (IU3 3c-3b,
//! `docs/plans/iu3.md` "Changed slots"): rebuilt and freed, as the box
//! build reports them (`layout/rebuilt.rs`); moved, as placement
//! reports them (`placement.rs`, IU3 3b); and whether the tree's shape
//! changed. What paint keeps is patched from this one value.

use crate::layout::{Key, Rebuilt};
use crate::painted::Painted;
use crate::stacking::Patched;

/// What changed, by slot, since the last paint.
#[derive(Debug)]
pub(crate) struct ChangedSlots {
    /// Nothing is kept: every box was built, or there is no last paint.
    pub(crate) every: bool,
    /// The slots a built box took.
    pub(crate) rebuilt: Vec<usize>,
    /// Each owner edited in place, by slot, with the slots placement must
    /// chain to it: the children it inserted and the owners rebuilt
    /// directly under it (`Rebuilt::to_chain`).
    pub(crate) to_chain: rustc_hash::FxHashMap<usize, Vec<usize>>,
    /// The slots whose box is gone, with the key each held.
    pub(crate) freed: Vec<(usize, Key)>,
    /// The kept slots whose rect or padding differs from the last
    /// paint's, as placement reports them; none until it runs.
    pub(crate) moved: Vec<usize>,
    /// The scroll containers whose offset as applied changed: their
    /// frames' shifts change, and no slot moves (`frames.rs`).
    pub(crate) offsets_moved: Vec<usize>,
    /// Each lane whose children may start elsewhere, with its first such
    /// child (`layout/written.rs`): a framed one's frames shift, and no
    /// slot moves (`frames_lane.rs`).
    pub(crate) started: Vec<(usize, usize)>,
    /// Each child taken out of a framed lane, with its container
    /// (`Written::lane_removed`): its frame is gone with it.
    pub(crate) lane_removed: Vec<(usize, usize)>,
    /// The scroll containers whose offset or range, unrounded, differs
    /// from when it was last settled (exact): their thumbs move, even
    /// when no slot is built or moved and no offset as applied moved.
    pub(crate) scroll_states: Vec<usize>,
    /// The lanes whose children became frames of their own or stopped
    /// being (`Placed::reframed`): scroll containers in them are in other
    /// frames, so the scroll frames are made afresh (`paint_frames.rs`),
    /// and their clips are redone, as a framed lane's rows under a rounded
    /// clip are in a rounded frame (`kept_order.rs` `reclipped`,
    /// `kept_clips_round.rs`).
    pub(crate) reframed: Vec<usize>,
    /// A slot was freed or newly taken, or a rebuilt box's children or
    /// `Stacking` differ: paint order, containing blocks and chains are
    /// spliced (`order_splice.rs`) or walked again (`kept_order.rs`).
    /// `Stacking` holds what decides containing blocks, so a box made
    /// absolute or a containing block with its children unchanged is
    /// caught. Every box has an outline step, so whether a box has an
    /// outline is not compared.
    pub(crate) shape_changed: bool,
    /// The rebuilt slots whose children differ from the box each
    /// replaced, with the children it had: what the order splice reads.
    pub(crate) reshaped: Vec<crate::layout::Reshaped>,
    /// What patching the stackings found: a rebuilt slot's stacking
    /// changed, or a freed slot held one other than the default.
    pub(crate) stackings: Patched,
}

impl ChangedSlots {
    /// What `rebuilt` changes since `last`, moved slots aside, and what
    /// patching the `stackings` found (`Stackings::patched`).
    pub(crate) fn of(rebuilt: Rebuilt, last: Option<&Painted>, stackings: Patched) -> Self {
        if rebuilt.every || last.is_none() {
            return Self::every(rebuilt);
        }
        Self {
            every: false,
            moved: Vec::new(),
            offsets_moved: Vec::new(),
            started: Vec::new(),
            lane_removed: Vec::new(),
            scroll_states: Vec::new(),
            reframed: Vec::new(),
            shape_changed: rebuilt.shape_changed || stackings.restacked,
            rebuilt: rebuilt.slots,
            to_chain: rebuilt.to_chain,
            freed: rebuilt.freed,
            reshaped: rebuilt.reshaped,
            stackings,
        }
    }

    /// Every slot of `rebuilt` changed.
    fn every(rebuilt: Rebuilt) -> Self {
        Self {
            every: true,
            rebuilt: rebuilt.slots,
            to_chain: rustc_hash::FxHashMap::default(),
            freed: rebuilt.freed,
            moved: Vec::new(),
            offsets_moved: Vec::new(),
            started: Vec::new(),
            lane_removed: Vec::new(),
            scroll_states: Vec::new(),
            reframed: Vec::new(),
            shape_changed: true,
            reshaped: Vec::new(),
            stackings: Patched {
                restacked: true,
                freed_stacked: true,
                freed_tops: true,
                freed_layers: Vec::new(),
            },
        }
    }

    /// Nothing kept, for a paint of every box afresh.
    pub(crate) fn all() -> Self {
        Self::every(Rebuilt::every(&[]))
    }

    /// How many boxes were built.
    pub(crate) fn built(&self) -> usize {
        self.rebuilt.len()
    }
}
