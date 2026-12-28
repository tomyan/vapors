//! Test-only: a hit test through the kept hits with one region composed
//! in, as a consumer would: the region's members' own hits leave the
//! ordinary list, and at the root's paint label the region answers by
//! its local hit (`layout/region_place.rs`), given where the root is
//! painted: its rect and clip in its frame, the frame, and the rounded
//! clips over its label. Everything else is the ordinary lookup's
//! (`kept_hits_query.rs`), so a test can hold the composition to it.
//! Where the root is left unpainted, or the region's rects cannot be
//! rebuilt (a lane would frame), the ordinary lookup answers alone.

use vapors_dom::NodeId;

use super::KeptHits;
use super::query::Rounding;
use crate::frames::Frames;
use crate::layout::BoxRect;
use crate::layout::region::{Member, RegionPlace, RegionRecord};
use crate::paint_labels::Label;

/// A region as a consumer holds it: its record, and where
/// its root is painted, all taken from the boxes the root keeps.
pub(crate) struct Region<'a> {
    pub(crate) record: &'a RegionRecord,
    /// The root's paint step's label.
    pub(crate) label: Label,
    /// The root's scroll frame.
    pub(crate) frame: usize,
    /// The root's border box in its frame.
    pub(crate) root: BoxRect,
    /// The clip the root paints under, in its frame.
    pub(crate) clip: Option<BoxRect>,
    /// Whether the root's box is painted this time, not left unpainted
    /// far from the view (`paint_skip_list.rs`): its members have no hits
    /// otherwise.
    pub(crate) root_painted: bool,
    /// The shared lane framing rule (`Document::lane_frames_children`).
    pub(crate) frames_children: &'a dyn Fn(usize, f64) -> bool,
    /// A member's border radii as its style gives them, CSS px.
    pub(crate) radii: &'a dyn Fn(NodeId) -> [f32; 4],
}

/// Whether the region answers a point, and its local hit if so.
enum RegionAnswer {
    Local(Option<NodeId>),
    /// The ordinary lookup answers alone.
    Ordinary,
}

impl KeptHits {
    /// The topmost element under `point` with `region` composed in: the
    /// ordinary hits other than the members', and the region's local hit
    /// at the root's label, which is above the root's own hit there; the
    /// ordinary lookup alone when the region cannot answer.
    pub(crate) fn hit_with_region(
        &self,
        point: [f32; 2],
        frames: &Frames,
        rounding: Rounding<'_>,
        region: &Region<'_>,
    ) -> Option<NodeId> {
        let answer = self.region_local_hit(point, (frames, rounding), region);
        let RegionAnswer::Local(local) = answer else {
            return self
                .ordinary_without(point, (frames, rounding), &[])
                .map(|(_, node)| node);
        };
        let members = &region.record.members;
        let ordinary = self.ordinary_without(point, (frames, rounding), members);
        let local = local.map(|node| (region.label, node));
        let top = match (ordinary, local) {
            (Some(o), Some(l)) => Some(if l.0 >= o.0 { l } else { o }),
            (o, l) => o.or(l),
        };
        top.map(|(_, node)| node)
    }

    /// The region's local hit under `point`, or that it cannot answer: its
    /// root left unpainted, or a lane in it that would frame.
    fn region_local_hit(
        &self,
        point: [f32; 2],
        (frames, rounding): (&Frames, Rounding<'_>),
        region: &Region<'_>,
    ) -> RegionAnswer {
        if !region.root_painted {
            return RegionAnswer::Ordinary;
        }
        let on_page = |rect: BoxRect| frames.hit(region.frame, rect);
        let uncut_on_page = |rect: BoxRect| frames.on_page(region.frame, rect);
        let rounded_holds = |at: [f32; 2]| {
            frames.round_holds(region.frame, at)
                && self.label_rounding_holds((region.label, region.frame), at, (frames, rounding))
        };
        let place = RegionPlace {
            root: region.root,
            clip: region.clip,
            on_page: &on_page,
            rounded_holds: &rounded_holds,
            frames_children: region.frames_children,
            radii: region.radii,
            uncut_on_page: &uncut_on_page,
        };
        match region.record.local_hit(point, &place) {
            Ok(local) => RegionAnswer::Local(local),
            Err(_) => RegionAnswer::Ordinary,
        }
    }

    /// The last ordinary hit holding `point`, by label, among those not
    /// `members`', with its label.
    fn ordinary_without(
        &self,
        point: [f32; 2],
        (frames, rounding): (&Frames, Rounding<'_>),
        members: &[Member],
    ) -> Option<(Label, NodeId)> {
        let hits = self.by_frame.values().flatten();
        let held = hits.filter(|hit| {
            !members.iter().any(|member| member.node == hit.1.1.0)
                && self.holds_at(hit, point, (frames, rounding))
        });
        held.max_by_key(|hit| hit.0)
            .map(|&(label, (_, (node, _)))| (label, node))
    }
}
