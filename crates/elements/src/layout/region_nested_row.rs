//! The row program in the nested evaluator (E559 arch, slice 2): a root
//! in the program's form (`region_row.rs`) is answered from its members'
//! boxes as built, and in a layout run its record is written from the
//! program's places; any other root, or ask, goes on to the nested tree.

use taffy::{LayoutInput, LayoutOutput, RunMode};
use vapors_dom::NodeId;

use super::keep_part::TreeParts;
use super::{NestedBoxes, RegionContent, RegionRecord};
use crate::layout::layout_box::{Content, LayoutBox};
use crate::layout::region::Member;
use crate::layout::region::content::{Entry, RunRecord};
use crate::layout::region::row::{Item, Shape};
use crate::layout::region_eval::RegionShared;

impl NestedBoxes<'_> {
    /// The row program's answer for `root` from its kept shape, with no
    /// member box built: any size query, and a layout run at the size
    /// the standing record was written at, which leaves the record as it
    /// is. `None` when boxes are needed: no shape is kept, the ask is not
    /// the program's, or the items would move.
    pub(super) fn kept_row_answer(
        &mut self,
        root: NodeId,
        inputs: &LayoutInput,
    ) -> Option<LayoutOutput> {
        let shape = self.rows.get(&root).filter(|_| self.programs)?;
        let answer = shape.answer(inputs).ok()?;
        let moved =
            inputs.run_mode == RunMode::PerformLayout && shape.recorded != Some(answer.output.size);
        if moved {
            return None;
        }
        self.counts.programs += 1;
        self.counts.unbuilt += 1;
        Some(answer.output)
    }

    /// The row program's answer for `root` over `held` (its boxes and
    /// tree parts), counted, its shape kept for the root's later asks;
    /// `held` back when the nested tree is to answer instead.
    #[expect(
        clippy::result_large_err,
        reason = "the Err is the caller's own `held`, moved back to it for the nested tree; a Box would allocate on each such ask"
    )]
    pub(super) fn row_answer(
        &mut self,
        root: (NodeId, usize),
        inputs: &LayoutInput,
        held: (Vec<LayoutBox>, TreeParts),
        shared: &mut RegionShared<'_>,
    ) -> Result<LayoutOutput, (Vec<LayoutBox>, TreeParts)> {
        // a shape kept for this root was read from these members (a root
        // built again loses its shape, `hold_guard_builds`): this
        // update's size query, or an earlier update, sized its items
        let kept = self.rows.remove(&root.0);
        let shape = kept.or_else(|| self.sized_shape(&held.0, shared));
        let Some(mut shape) = shape.filter(|_| self.programs) else {
            self.counts.left_form += usize::from(self.programs);
            return Err(held);
        };
        let Ok(answer) = shape.answer(inputs) else {
            self.counts.left_ask += 1;
            self.rows.insert(root.0, shape);
            return Err(held);
        };
        self.counts.programs += 1;
        let (mut boxes, parts) = held;
        if inputs.run_mode == RunMode::PerformLayout {
            let (record, content) = self.row_record(root, &answer.items, &mut boxes);
            self.counts.row_members_recorded += record.members.len() + content.runs.len();
            self.records.insert(root.0, record);
            self.contents.insert(root.0, content);
            shape.recorded = Some(answer.output.size);
            self.release(boxes);
        } else if self.keep {
            self.keep_sized(root.0, boxes, parts);
        } else {
            self.release(boxes);
        }
        self.rows.insert(root.0, shape);
        Ok(answer.output)
    }

    /// The shape of the root in `boxes`, its items sized and counted.
    fn sized_shape(&mut self, boxes: &[LayoutBox], shared: &mut RegionShared<'_>) -> Option<Shape> {
        let shape = Shape::of(boxes, shared)?;
        self.counts.row_items_sized += shape.items();
        Some(shape)
    }

    /// The record of a row laid out by the program: each item a member
    /// of the root, its text a run at the item's origin, in slot order.
    /// The runs are moved out of `boxes`.
    fn row_record(
        &self,
        (root, root_slot): (NodeId, usize),
        items: &[Item],
        boxes: &mut [LayoutBox],
    ) -> (RegionRecord, RegionContent) {
        let (mut members, mut content) =
            (Vec::with_capacity(items.len()), RegionContent::default());
        // a node-free root's items are its template's elements, named
        // as the nested tree's record names them
        let mut template = super::instance_part::template_walk(self.source, root);
        for (at, item) in items.iter().enumerate() {
            let Content::Element(node) = boxes[item.at].content else {
                unreachable!("a row's item is an element's box (region_row.rs sized)");
            };
            let used = &self.source.used[&node];
            content.order.push(Entry::Member(at));
            let mut member = Member {
                node,
                slot: item.at,
                parent: None,
                location: item.location,
                size: item.size,
                padding: item.padding,
                border: [0.0; 2],
                takes_pointer: used.takes_pointer,
                visible: used.visible,
                template: None,
            };
            if let Some(walk) = template.as_mut() {
                super::instance_part::name_member(root, &mut member, walk, &mut content);
            }
            members.push(member);
            if let Some((slot, size)) = item.text {
                content.order.push(Entry::Run(content.runs.len()));
                content
                    .runs
                    .push(run_record(&mut boxes[slot], at, (item.inset, size)));
            }
        }
        let record = RegionRecord {
            root,
            root_slot,
            members,
        };
        (record, content)
    }
}

/// The run of the text box `own`, moved out, at `location` in member
/// `parent` (its origin but in a pill).
fn run_record(
    own: &mut LayoutBox,
    parent: usize,
    (location, size): ([f32; 2], [f32; 2]),
) -> RunRecord {
    let Content::Text(run) = std::mem::replace(&mut own.content, Content::Vacant) else {
        unreachable!("a row item's text is a text box (region_row.rs sized)");
    };
    RunRecord {
        parent: Some(parent),
        location,
        size,
        run,
    }
}

#[cfg(test)]
#[path = "region_nested_row_form_tests.rs"]
mod form_tests;
