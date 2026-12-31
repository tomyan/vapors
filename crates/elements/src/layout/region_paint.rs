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
            Entry::Member(at) => {
                let template = content.template_styles.get(at).map(|used| &**used);
                member((record.members[at].node, template), rects[at], input, out);
            }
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

/// A member's hit and cursor when it takes the pointer, with its rounded
/// border box when it has one, then its decoration.
fn member(
    (node, template): (NodeId, Option<&crate::style::Used>),
    rect: BoxRect,
    input: &PaintInput<'_>,
    out: &mut Painting,
) {
    let used = template.unwrap_or_else(|| &input.used[&node]);
    if used.visible && used.takes_pointer {
        let clip = input.clip.map(|clip| clip.rect);
        out.hits.push((node, crate::clip::within(clip, rect)));
        out.cursors.insert(node, used.cursor);
        let radii = crate::clip_rounded::border_radii(rect, used.decoration.radii);
        if radii.iter().any(|radius| *radius > 0.0) {
            out.member_shapes.push((node, rect, radii));
        }
    }
    crate::paint_own::paint_decoration_used((node, used), rect, input, out);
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

/// Whether each run of the region rooted at `root` is plain text of a
/// font size at most `size`: what `paint_skip_reach.rs` asks of a text
/// box before leaving it unpainted.
pub(crate) fn runs_plain_within(root: NodeId, input: &PaintInput<'_>, size: f32) -> bool {
    let mut runs = standing(root, input).1.runs.iter();
    runs.all(|run| run.run.spans.is_empty() && run.run.style.size <= size)
}

/// How far past the border box of the region rooted at `root`, `size`
/// wide and high, its members and runs may paint, CSS px: a member's box
/// plus `reach` of its style, a run's box plus `glyphs` font sizes
/// (`paint_skip_reach.rs`). Infinite when a place or reach is not finite.
pub(crate) fn reach_past_root(
    root: NodeId,
    size: [f32; 2],
    input: &PaintInput<'_>,
    (reach, glyphs): (fn(&crate::style::Used) -> f32, f32),
) -> f32 {
    let (record, content) = standing(root, input);
    let root_box = BoxRect {
        x: 0.0,
        y: 0.0,
        width: size[0],
        height: size[1],
    };
    let rects = record.rects(root_box);
    let members = record.members.iter().zip(&rects).enumerate();
    let members = members.map(|(at, (member, &rect))| {
        let template = content.template_styles.get(at).map(|used| &**used);
        past(root_box, rect) + reach(template.unwrap_or_else(|| &input.used[&member.node]))
    });
    let runs = content.runs.iter().map(|run| {
        let parent = run.parent.map_or(root_box, |at| rects[at]);
        let [x, y] = [parent.x + run.location[0], parent.y + run.location[1]];
        let place = BoxRect {
            x,
            y,
            width: run.size[0],
            height: run.size[1],
        };
        past(root_box, place) + run.run.style.size * glyphs
    });
    members.chain(runs).fold(0.0, furthest)
}

/// How far `rect` lies past `root` on its furthest side, 0 inside it.
/// No test makes this non-zero. A member placed past the root whose box
/// meets the view keeps the row near (`layout/lane.rs`
/// `children_between`), so the skip is not asked; one placed past the
/// root and still off view is counted here.
fn past(root: BoxRect, rect: BoxRect) -> f32 {
    let right = rect.x + rect.width - (root.x + root.width);
    let bottom = rect.y + rect.height - (root.y + root.height);
    [root.x - rect.x, root.y - rect.y, right, bottom]
        .into_iter()
        .fold(0.0, furthest)
}

/// The further of two reaches; infinite when either is not finite, as
/// `f32::max` would drop a NaN.
fn furthest(most: f32, reach: f32) -> f32 {
    if most.is_finite() && reach.is_finite() {
        most.max(reach)
    } else {
        f32::INFINITY
    }
}
