//! The record check from today's boxes (test only): the tests' oracle
//! for kept region records, and where a record and the boxes disagree.

use vapors_dom::NodeId;

use super::{Member, Refused, RegionRecord};
use crate::document::Document;

/// Where a record and today's boxes disagree (the tests' record check).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mismatch {
    /// A member's slot, parent member, place, size, paddings or flags are
    /// not today's (or, in `rects_check`, its rebuilt rect is not today's
    /// rect).
    Member(NodeId),
    /// The members are not the root's descendant elements with boxes.
    Members,
    /// The record is another root's, or its root's slot is not the one
    /// the root has now (a stale slot asks the framing rule about another
    /// box's lane).
    Root,
    /// The subtree no longer forms a region, and why.
    Refused(Refused),
}

/// The record check from today's boxes: the tests' oracle for kept records.
impl Document {
    /// `root`'s region record from today's boxes, or why it keeps them.
    pub(crate) fn region_record(&self, root: NodeId) -> Result<RegionRecord, Refused> {
        let painted = self.painted().ok_or(Refused::NotLaidOut)?;
        painted.border_box(root).ok_or(Refused::Hidden)?;
        self.admit_root(root)?;
        let root_slot = self.slot_of(root)?;
        let members = self.members_of(root)?;
        self.rounded_only_in_a_row(root_slot, &members)?;
        let record = RegionRecord {
            root,
            root_slot,
            members,
        };
        match self.misplaced(&record)? {
            Some(node) => Err(Refused::Misplaced(node)),
            None => Ok(record),
        }
    }

    /// `Ok` unless a member has a rounded corner and the root, in slot
    /// `root`, is no row in the row program's form, as the build guard
    /// holds it (`region_style.rs` `rounded`).
    fn rounded_only_in_a_row(&self, root: usize, members: &[Member]) -> Result<(), Refused> {
        let rounded = |member: &&Member| {
            let used = self.used_of(member.node);
            used.is_some_and(super::guard_style::rounded)
        };
        let Some(member) = members.iter().find(rounded) else {
            return Ok(());
        };
        if super::row::in_form_at(&self.boxes.placed.boxes, root) {
            return Ok(());
        }
        Err(Refused::Rounded(member.node))
    }

    /// `root`'s descendant elements with boxes as members, each admitted.
    fn members_of(&self, root: NodeId) -> Result<Vec<Member>, Refused> {
        let mut members: Vec<Member> = Vec::new();
        for node in self.descendant_elements(root)? {
            self.admit(node)?;
            let parent = self.parent_member(node, root, &members)?;
            members.push(self.member(node, root, parent)?);
        }
        Ok(members)
    }

    /// Whether `record` is the record `root` forms now, whole: its root,
    /// its root's slot, and its members, each with today's slot, parent
    /// member, place, size, paddings and flags. A fresh record's rebuilt rects are today's (formation checks
    /// them), so equal members rebuild today's rects too.
    pub(crate) fn region_check(&self, root: NodeId, record: &RegionRecord) -> Result<(), Mismatch> {
        let fresh = self.region_record(root).map_err(Mismatch::Refused)?;
        if (fresh.root, fresh.root_slot) != (record.root, record.root_slot) {
            return Err(Mismatch::Root);
        }
        let nodes = |r: &RegionRecord| r.members.iter().map(|m| m.node).collect::<Vec<_>>();
        if nodes(&fresh) != nodes(record) {
            return Err(Mismatch::Members);
        }
        let differs = fresh
            .members
            .iter()
            .zip(&record.members)
            .find(|(f, r)| f != r);
        differs.map_or(Ok(()), |(member, _)| Err(Mismatch::Member(member.node)))
    }
}
