//! The debug check of the build guard (E601 / E600-S3): every region an
//! update laid out is one the record check admits. A fresh build with
//! regions off is laid out; each record's members must be its element
//! boxes in tree order, each admitted by the record guard's own answers
//! (`region_style.rs`) on those boxes, placed where the record says
//! (within `layout_check`'s tolerance), and none so far down its frame
//! that a lane would frame it (`lane.rs` `FRAMED_DEPTH`).

use rustc_hash::FxHashMap;
use vapors_dom::NodeId;

use super::RegionRecord;
use super::guard_style::member as admitted_member;
use crate::document::Document;
use crate::layout::boxes::Source;
use crate::layout::lane::FRAMED_DEPTH;
use crate::layout::layout_box::{Content, LayoutBox};
use crate::layout::layout_check::{Inputs, fresh_layout, tolerance};
use crate::update::Viewport;

/// Where a stale record or entry points, and how to rerun it.
const STALE: &str = "keep_regions must replace a root's record with its last layout's and forget a dropped one's \
    members (layout/region_held.rs); reproduce with cargo nextest run -p vapors-elements layout::region";

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the build guard (layout/region_build.rs) admitted a region the record check refuses: \
    make it refuse the same, from layout/region_style.rs; reproduce with cargo nextest run -p vapors-elements layout::region";

impl Document {
    /// Panics naming the first region the record check refuses.
    pub(crate) fn check_regions_against_fresh(&mut self, viewport: Viewport) {
        if self.boxes.regions.is_empty() {
            return;
        }
        let root = self.root();
        let kept = self.kept.as_ref().expect("styled keeps the styles");
        let source = Source {
            arena: &self.arena,
            used: &kept.used,
            images: &self.images,
            text_marks: None,
            regions_on: false,
            guard_built: crate::layout::region::nested::GuardBuilt::default(),
        };
        let inputs = Inputs {
            fonts: &mut self.fonts,
            calcs: &kept.calcs,
            viewport,
        };
        let fresh = fresh_layout(&source, root, inputs);
        let by_node: FxHashMap<NodeId, &LayoutBox> = fresh
            .boxes
            .iter()
            .filter_map(|b| match b.content {
                Content::Element(node) => Some((node, b)),
                _ => None,
            })
            .collect();
        let painted = self.painted.as_ref().map(|p| &p.rects);
        check_entries(&self.boxes.regions);
        for record in self.boxes.regions.records() {
            // a node-free instance's record has no fresh nodes to hold it
            // to (E712 proof mode): its tests compare frames instead
            if record
                .members
                .iter()
                .any(|member| member.template_used.is_some())
            {
                continue;
            }
            check_members(record, &fresh_members(self, record.root, &by_node));
            check_record(record, &source, &by_node);
            let at = painted.and_then(|rects| rects.get(&record.root)).copied();
            if let Some(at) = at {
                check_depth(record, at);
            }
        }
    }
}

fn check_record(
    record: &RegionRecord,
    source: &Source<'_>,
    by_node: &FxHashMap<NodeId, &LayoutBox>,
) {
    for member in &record.members {
        let fresh = by_node.get(&member.node).unwrap_or_else(|| {
            panic!(
                "member {:?} of {:?} has no box with regions off; {FIX}",
                member.node, record.root
            )
        });
        let used = &source.used[&member.node];
        if let Err(refused) = admitted_member(member.node, used, Some(fresh)) {
            panic!(
                "region {:?} holds a member the record check refuses: {refused:?}; {FIX}",
                record.root
            );
        }
        let size = [fresh.layout.size.width, fresh.layout.size.height];
        let terms = record.members.len() + 1;
        let off = (0..2).any(|axis| {
            (size[axis] - member.size[axis]).abs() > tolerance(size[axis], member.size[axis], terms)
        });
        assert!(
            !off,
            "member {:?} of {:?} is {:?} with regions off, {:?} in its record; {FIX}",
            member.node, record.root, size, member.size
        );
    }
}

/// `root`'s descendant elements with a box in the fresh layout, in tree
/// order, each passed over with its subtree when it has none.
fn fresh_members(
    doc: &Document,
    root: NodeId,
    by_node: &FxHashMap<NodeId, &LayoutBox>,
) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut stack: Vec<NodeId> = doc.children(root).into_iter().rev().collect();
    while let Some(node) = stack.pop() {
        if doc.arena.get(node, "region check").element().is_some() && by_node.contains_key(&node) {
            found.push(node);
            stack.extend(doc.children(node).into_iter().rev());
        }
    }
    found
}

/// Panics when `record`'s members are not `fresh`, in order: a record
/// not rebuilt after an edit under its root.
fn check_members(record: &RegionRecord, fresh: &[NodeId]) {
    let held: Vec<NodeId> = record.members.iter().map(|m| m.node).collect();
    assert_eq!(
        held, fresh,
        "region {:?}'s members are not its descendant elements with regions off: a member edit did not lay \
         its root out again; {STALE}",
        record.root
    );
}

/// Panics when a member entry names no standing record that holds the
/// member, or a record's member has no entry naming its root.
fn check_entries(regions: &super::held::Regions) {
    let entered = |r: &RegionRecord| {
        r.members
            .iter()
            .filter(|m| m.template_used.is_none())
            .count()
    };
    let members: usize = regions.records().map(entered).sum();
    for record in regions.records() {
        for member in record
            .members
            .iter()
            .filter(|member| member.template_used.is_none())
        {
            let root = regions.root_of(member.node);
            assert_eq!(
                root,
                Some(record.root),
                "member {:?}'s entry names {root:?}, not its record's root; {STALE}",
                member.node
            );
        }
    }
    assert_eq!(
        regions.roots_held(),
        members,
        "a member entry is left for a member no record holds; {STALE}"
    );
}

fn check_depth(record: &RegionRecord, at: crate::layout::BoxRect) {
    let deepest = record
        .rects(at)
        .iter()
        .map(|r| f64::from(r.y + r.height))
        .fold(0.0, f64::max);
    assert!(
        deepest < FRAMED_DEPTH,
        "region {:?} reaches {deepest} px down, where a lane would frame its children; {FIX}",
        record.root
    );
}
