//! The row program in the nested evaluator (E559 arch, slice 2): a root
//! in the program's form (`region_row.rs`) is answered from its members'
//! boxes as built, and in a layout run its record is written from the
//! program's places; any other root, or ask, goes on to the nested tree.

use taffy::{LayoutInput, LayoutOutput, RunMode};
use vapors_dom::NodeId;

use super::keep_part::TreeParts;
use super::{NestedBoxes, RegionContent, RegionRecord};
use crate::layout::layout_box::{Content, LayoutBox};
use crate::layout::region::content::{Entry, RunRecord};
use crate::layout::region::row::{self, Item, Left};
use crate::layout::region::Member;
use crate::layout::region_eval::RegionShared;

impl NestedBoxes<'_> {
    /// The row program's answer for `root` over `held` (its boxes and
    /// tree parts), counted; `held` back when the nested tree is to
    /// answer instead.
    pub(super) fn row_answer(
        &mut self,
        root: (NodeId, usize),
        inputs: &LayoutInput,
        held: (Vec<LayoutBox>, TreeParts),
        shared: &mut RegionShared<'_>,
    ) -> Result<LayoutOutput, (Vec<LayoutBox>, TreeParts)> {
        if !self.programs {
            return Err(held);
        }
        let answer = match row::answer(&held.0, inputs, shared) {
            Ok(answer) => answer,
            Err(Left::Form) => {
                self.counts.left_form += 1;
                return Err(held);
            }
            Err(Left::Ask) => {
                self.counts.left_ask += 1;
                return Err(held);
            }
        };
        self.counts.programs += 1;
        let (mut boxes, parts) = held;
        if inputs.run_mode == RunMode::PerformLayout {
            let (record, content) = self.row_record(root, &answer.items, &mut boxes);
            self.records.insert(root.0, record);
            self.contents.insert(root.0, content);
            self.release(boxes);
        } else if self.keep {
            self.keep_sized(root.0, boxes, parts);
        } else {
            self.release(boxes);
        }
        Ok(answer.output)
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
        let (mut members, mut content) = (Vec::with_capacity(items.len()), RegionContent::default());
        for (at, item) in items.iter().enumerate() {
            let Content::Element(node) = boxes[item.at].content else {
                unreachable!("a row's item is an element's box (region_row.rs sized)");
            };
            let used = &self.source.used[&node];
            content.order.push(Entry::Member(at));
            members.push(Member {
                node,
                slot: item.at,
                parent: None,
                location: item.location,
                size: item.size,
                padding: [0.0; 4],
                border: [0.0; 2],
                takes_pointer: used.takes_pointer,
                visible: used.visible,
            });
            if let Some((slot, size)) = item.text {
                content.order.push(Entry::Run(content.runs.len()));
                content.runs.push(run_record(&mut boxes[slot], at, size));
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

/// The run of the text box `own`, moved out, at the origin of member `parent`.
fn run_record(own: &mut LayoutBox, parent: usize, size: [f32; 2]) -> RunRecord {
    let Content::Text(run) = std::mem::replace(&mut own.content, Content::Vacant) else {
        unreachable!("a row item's text is a text box (region_row.rs sized)");
    };
    RunRecord {
        parent: Some(parent),
        location: [0.0; 2],
        size,
        run,
    }
}
