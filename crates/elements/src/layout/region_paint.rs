//! A region root's part paints its members (E559 P2 slices 4 and 5):
//! each member's hit, cursor and decoration, and each run's text, at the
//! root's paint label in tree order after the root's own, the order
//! today's paint visits their boxes; so the last member holding a point
//! is the topmost (members are in flow, never layered). Rects come from
//! the record, added from the root's rect as placement adds them.

use vapors_dom::NodeId;

use super::content::Entry;
use crate::layout::BoxRect;
use crate::paint::PaintInput;
use crate::painting::Painting;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "a region root's box was painted with no standing record: keep_regions must hold every region root \
    laid out (layout/region_held.rs); reproduce with cargo nextest run -p vapors-elements layout::region";

/// Paints the members of the region rooted at `root`, painted at `rect`:
/// each member's hit, cursor and decoration, and each run's text, in tree
/// order.
// Kept out of line: called from every box's ordinary path, which must
// not grow by this region-only code (E674).
#[inline(never)]
pub(crate) fn members(root: NodeId, rect: BoxRect, input: &mut PaintInput<'_>, out: &mut Painting) {
    let regions = input
        .regions
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    let record = regions
        .record(root)
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    let content = regions
        .content(root)
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    out.members += content.order.len();
    let rects = record.rects(rect);
    let parent_rect = |parent: Option<usize>| parent.map_or(rect, |at| rects[at]);
    for &entry in &content.order {
        match entry {
            Entry::Member(at) => member(record.members[at].node, rects[at], input, out),
            Entry::Run(at) => {
                let run = &content.runs[at];
                let parent = parent_rect(run.parent);
                let place = BoxRect {
                    x: parent.x + run.location[0],
                    y: parent.y + run.location[1],
                    width: run.size[0],
                    height: run.size[1],
                };
                crate::paint_own::paint_text(&run.run, place, input, out);
            }
        }
    }
}

/// A member's hit and cursor when it takes the pointer, then its decoration.
fn member(node: NodeId, rect: BoxRect, input: &PaintInput<'_>, out: &mut Painting) {
    let used = &input.used[&node];
    if used.visible && used.takes_pointer {
        let clip = input.clip.map(|clip| clip.rect);
        out.hits.push((node, crate::clip::within(clip, rect)));
        out.cursors.insert(node, used.cursor);
    }
    crate::paint_own::paint_decoration(node, rect, input, out);
}

/// The record and content of the region rooted at `root`.
fn standing<'a>(
    root: NodeId,
    input: &PaintInput<'a>,
) -> (&'a super::RegionRecord, &'a super::content::RegionContent) {
    let regions = input
        .regions
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    let record = regions
        .record(root)
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    let content = regions
        .content(root)
        .unwrap_or_else(|| panic!("root {root:?}: {FIX}"));
    (record, content)
}

/// Puts each member of the region rooted at `root`, left unpainted,
/// among `visible` or takes it out, as painting the root's part would
/// (`paint_skip.rs` `note_visible`).
pub(crate) fn note_visible(
    root: NodeId,
    input: &PaintInput<'_>,
    visible: &mut crate::node_map::NodeSet,
) {
    for member in &standing(root, input).0.members {
        if input.used[&member.node].visible {
            visible.insert(member.node);
        } else {
            visible.remove(&member.node);
        }
    }
}

/// Whether each run of the region rooted at `root` is plain text of a
/// font size at most `size`: what `paint_skip_reach.rs` asks of a text
/// box before leaving it unpainted.
pub(crate) fn runs_plain_within(root: NodeId, input: &PaintInput<'_>, size: f32) -> bool {
    let mut runs = standing(root, input).1.runs.iter();
    runs.all(|run| run.run.spans.is_empty() && run.run.style.size <= size)
}
