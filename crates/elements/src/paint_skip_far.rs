//! Which rows of a framed lane are far from its view: a row is near when
//! its box or overflow meets the view grown by one view above and below
//! (`Frames::rows_near`). Each lane is searched once a paint, when one of
//! its rows is first asked about.

use rustc_hash::{FxHashMap, FxHashSet};

use crate::clip_chain::{MAX_CLIP_CHAIN, lane_row_links};
use crate::frames::Frames;
use crate::kept_order::KeptOrder;
use crate::layout::BoxRect;

/// The boxes left unpainted, by their lane row.
pub(crate) type Unpainted = FxHashMap<usize, Vec<usize>>;

/// How tall a lane's view is, CSS px, and its near rows; `None` when
/// every row is taken as near.
type Near = Option<(f32, FxHashSet<usize>)>;

/// A far row's rect and how tall its lane's view is, CSS px.
type Far = (BoxRect, f32);

/// The framed lanes' rows, as one paint asks about them.
pub(crate) struct FarRows<'a> {
    rects: &'a [BoxRect],
    order: &'a KeptOrder,
    lanes: FxHashMap<usize, Near>,
    /// The last frame asked about, and its row when it is a far one.
    last: Option<(usize, Option<Far>)>,
}

impl<'a> FarRows<'a> {
    pub(crate) fn new(rects: &'a [BoxRect], order: &'a KeptOrder) -> Self {
        Self {
            rects,
            order,
            lanes: FxHashMap::default(),
            last: None,
        }
    }

    /// The row framed by `frame`, when it is a far row of a framed lane.
    pub(crate) fn far_row(&mut self, frame: usize, frames: &Frames) -> Option<Far> {
        if let Some((_, far)) = self.last.filter(|&(last, _)| last == frame) {
            return far;
        }
        let far = frames.framed_lane_of(frame).and_then(|lane| {
            let order = self.order;
            let near = (self.lanes.entry(lane)).or_insert_with(|| near_rows(order, frames, lane));
            let (view, rows) = near.as_ref()?;
            (!rows.contains(&frame)).then(|| (self.rects[frame], *view))
        });
        self.last = Some((frame, far));
        far
    }

    /// The near rows of `lane`; every row with a box listed when all are
    /// taken as near.
    pub(crate) fn rows_to_paint(
        &mut self,
        lane: usize,
        frames: &Frames,
        unpainted: &Unpainted,
    ) -> Vec<usize> {
        let near = self.lanes.remove(&lane);
        if let Some((_, rows)) = near.unwrap_or_else(|| near_rows(self.order, frames, lane)) {
            return rows.into_iter().collect();
        }
        let in_lane = |row: &usize| frames.framed_lane_of(*row) == Some(lane);
        unpainted.keys().copied().filter(in_lane).collect()
    }
}

/// The near rows of `lane`. Every row is taken as near when the lane's
/// frame has no clip, or when a box's own clip would take its chain past
/// `MAX_CLIP_CHAIN`: paint refuses such a box (`clip_chain_frames.rs`),
/// and one left unpainted would be refused only once it came near.
fn near_rows(order: &KeptOrder, frames: &Frames, lane: usize) -> Near {
    if lane_row_links(order, frames, lane) + 1 > MAX_CLIP_CHAIN {
        return None;
    }
    let (view, rows) = frames.rows_near(lane)?;
    Some((view, rows.into_iter().collect()))
}
