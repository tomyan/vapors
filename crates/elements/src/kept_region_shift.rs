//! A moved region root's kept paint shifted in place (E663): the root's
//! part holds its members' hits and decoration and its runs' text
//! (`layout/region_paint.rs`), each made from the root's rect and its
//! record. The part is shifted with the root (`kept_shift.rs`) only
//! when every member's border box, added from the root's old and new
//! rects as paint adds it, snaps to the device grid moved by the root's
//! whole delta, and the part is, bit for bit, what the standing record
//! makes at the old rect: one text item a run at that run's place, each
//! hit the root's or a member's border box cut to the clip, every other
//! item on whole device pixels. Text and hits are then made again from
//! the new rect, as paint makes them. Anything else is painted again.

use vapors_dom::NodeId;
use vapors_scene::Item;

use crate::kept_box::{BoxFrom, KeptBox};
use crate::kept_shift_items::whole_item;
use crate::layout::BoxRect;
use crate::layout::region::RegionRecord;
use crate::layout::region::content::{Entry, RegionContent};

/// What a shifted region part's text and hits are made from at its
/// root's new rect.
pub(crate) struct Moved {
    /// Each run's place, in paint order: one a text item.
    pub(crate) texts: Vec<BoxRect>,
    /// Each hit's rect, in the part's order.
    pub(crate) hits: Vec<BoxRect>,
    /// Each rounded member's border box, in the part's order.
    pub(crate) shapes: Vec<BoxRect>,
}

impl Moved {
    /// Makes `kept`'s hits again at their new rects.
    // Kept out of line of every shifted box's path (E674).
    #[inline(never)]
    pub(crate) fn set_hits(&self, kept: &mut KeptBox) {
        let nodes = kept.own.hits.iter().map(|(node, _)| *node);
        kept.own.hits = nodes.zip(self.hits.iter().copied()).collect();
        kept.own.set_member_shape_rects(&self.shapes);
    }
}

/// A region at its root's old and new rects.
struct Places<'a> {
    record: &'a RegionRecord,
    root: NodeId,
    /// The root's rect and clip, then each member's rect: old, new.
    at: [(&'a BoxFrom, Vec<BoxRect>); 2],
}

/// How `part`, the kept paint of the region `record` and `content`
/// stand for, moves from what it shows to `to`; `None` when a shift by
/// `delta` device pixels is not exactly a new paint.
// Kept out of line of every shifted box's path (E674).
#[inline(never)]
pub(crate) fn moved(
    part: &KeptBox,
    (record, content): (&RegionRecord, &RegionContent),
    to: &BoxFrom,
    (delta, scale): ([f32; 2], f32),
) -> Option<Moved> {
    let at = [&part.from, to].map(|from| (from, record.rects(from.rect)));
    let snap = |(old, new): (&BoxRect, &BoxRect)| {
        crate::kept_shift::snaps_by(&[*old], &[*new], delta, scale)
    };
    if !at[0].1.iter().zip(&at[1].1).all(snap) {
        return None;
    }
    let places = Places {
        record,
        root: record.root,
        at,
    };
    let texts = places.texts(part, content, scale)?;
    let hits = places.hits(part)?;
    let shapes = places.shapes(part)?;
    let outline = part.outline().items().iter().all(whole_item);
    outline.then_some(Moved {
        texts,
        hits,
        shapes,
    })
}

impl Places<'_> {
    /// Each run's new place, when the part's text items are the runs'
    /// at their old places and its other items lie on whole pixels.
    // Exact: an origin is made from its run's place, bit for bit.
    #[allow(clippy::float_cmp)]
    fn texts(&self, part: &KeptBox, content: &RegionContent, scale: f32) -> Option<Vec<BoxRect>> {
        let runs = content.order.iter().filter_map(|entry| match entry {
            Entry::Run(at) => Some(&content.runs[*at]),
            Entry::Member(_) => None,
        });
        let mut places = runs.map(|run| [0, 1].map(|when| self.run_place(when, run.parent, run)));
        let mut texts = Vec::new();
        for item in part.own.scene.items() {
            let Item::Text { origin, .. } = item else {
                if !whole_item(item) {
                    return None;
                }
                continue;
            };
            let [old, new] = places.next()?;
            if *origin != [old.x * scale, old.y * scale] {
                return None;
            }
            texts.push(new);
        }
        places.next().is_none().then_some(texts)
    }

    /// A run's place at the old (`0`) or new (`1`) rect, as
    /// `layout/region_paint.rs` adds it.
    fn run_place(
        &self,
        when: usize,
        parent: Option<usize>,
        run: &crate::layout::region::content::RunRecord,
    ) -> BoxRect {
        let (from, rects) = &self.at[when];
        let parent = parent.map_or(from.rect, |at| rects[at]);
        BoxRect {
            x: parent.x + run.location[0],
            y: parent.y + run.location[1],
            width: run.size[0],
            height: run.size[1],
        }
    }

    /// Each rounded member's new border box, when each of the part's
    /// member shapes is its member's old border box.
    fn shapes(&self, part: &KeptBox) -> Option<Vec<BoxRect>> {
        let rect = |when: usize, node: NodeId| {
            let at = self.record.members.iter().position(|m| m.node == node)?;
            Some(self.at[when].1[at])
        };
        let moved = |&(node, old, _): &(NodeId, BoxRect, [f32; 4])| {
            (rect(0, node)? == old).then(|| rect(1, node)).flatten()
        };
        part.own.member_shapes().iter().map(moved).collect()
    }

    /// Each hit's new rect, when each of the part's hits is its node's
    /// old border box cut to the old clip.
    fn hits(&self, part: &KeptBox) -> Option<Vec<BoxRect>> {
        let hit = |when: usize, node: NodeId| {
            let (from, rects) = &self.at[when];
            let rect = if node == self.root {
                from.rect
            } else {
                rects[self.record.members.iter().position(|m| m.node == node)?]
            };
            let clip = from.clip.map(crate::clip::BoxClip::square_rect);
            Some(crate::clip::within(clip, rect))
        };
        let moved = |(node, old): &(NodeId, BoxRect)| {
            (hit(0, *node)? == *old).then(|| hit(1, *node)).flatten()
        };
        part.own.hits.iter().map(moved).collect()
    }
}
