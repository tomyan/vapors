//! The thumbs a splice puts back against a fresh walk's order
//! (`paint_order.rs`, outlines included): kept steps walked before a
//! change, the change made as a splice makes it (freed steps taken out,
//! or the new rows' steps put in with the noted thumb where it was), the
//! noted thumbs put back, and the result compared with the steps walked
//! after the change; or the decline a walk counts instead.

use taffy::Style;
use vapors_dom::NodeId;

use crate::layout::{Content, LayoutBox};
use crate::paint_labels::Label;
use crate::paint_order::{Stacking, Step, paint_steps_and_top};
use crate::splice_decline::SpliceDecline;
use crate::stacking::Stackings;

const FIX: &str = "a thumb the splice puts back must land where a walk puts it \
    (kept_order_thumbs.rs, thumb_order.rs); reproduce: cargo test -p vapors-elements \
    kept_order_splice::thumbs";

/// Boxes whose parents are `parents`; a box with none, past the root,
/// is out of the tree (freed, or not yet put in).
fn tree(parents: &[Option<usize>]) -> Vec<LayoutBox> {
    let mut boxes: Vec<LayoutBox> = (0..parents.len())
        .map(|i| LayoutBox::new(Content::Element(NodeId(i as u64)), Style::default().into()))
        .collect();
    for (child, parent) in parents.iter().enumerate() {
        if let Some(parent) = parent {
            boxes[*parent].children.push(child);
        }
    }
    boxes
}

fn stackings(count: usize, set: &[(usize, Stacking)]) -> Stackings {
    let mut slots = vec![Some(Stacking::default()); count];
    for &(slot, stacking) in set {
        slots[slot] = Some(stacking);
    }
    Stackings::from_slots(slots)
}

fn walk(boxes: &[LayoutBox], stackings: &Stackings) -> Vec<Step> {
    paint_steps_and_top(boxes, &|slot| stackings.get(slot)).0
}

/// The noted thumbs of `scrollers` put back in `steps` (`labels` 0 where
/// a step was put in): the steps, or the decline.
fn put_back(
    (steps, labels): (Vec<Step>, Vec<Label>),
    scrollers: &[(usize, SpliceDecline)],
    (boxes, stackings): (&[LayoutBox], &Stackings),
) -> Result<Vec<Step>, SpliceDecline> {
    let mut removed = Vec::new();
    super::put_back((steps, labels), scrollers, (boxes, stackings), &mut removed)
        .map(|(steps, _, _)| steps)
}

/// The kept steps and labels with the freed steps taken out, the steps
/// walked after, and the boxes and stackings after.
type Freed = (
    (Vec<Step>, Vec<Label>),
    Vec<Step>,
    Vec<LayoutBox>,
    Stackings,
);

/// The kept steps before, with the `freed` slots' steps taken out, and
/// the steps walked after.
fn freed(before: &[Option<usize>], freed: &[usize], set: &[(usize, Stacking)]) -> Freed {
    let stackings = stackings(before.len(), set);
    let kept = walk(&tree(before), &stackings);
    let mut after = before.to_vec();
    for &slot in freed {
        after[slot] = None;
    }
    let after_boxes = tree(&after);
    let (steps, labels): (Vec<Step>, Vec<Label>) = (1..)
        .map(|label| label * 10)
        .zip(kept)
        .filter(|(_, step)| !freed.contains(&step.index()))
        .map(|(label, step)| (step, label))
        .unzip();
    let walked = walk(&after_boxes, &stackings);
    ((steps, labels), walked, after_boxes, stackings)
}

fn positioned(z: Option<i32>) -> Stacking {
    Stacking {
        positioned: true,
        z,
        ..Stacking::default()
    }
}

fn scroller(stacking: Stacking) -> Stacking {
    Stacking {
        scrolls: true,
        ..stacking
    }
}

/// Root 0, scroller 1, rows 2, 3 and 4 inside it.
const ROWS: [Option<usize>; 5] = [None, Some(0), Some(1), Some(1), Some(1)];

#[test]
fn a_freed_last_row_of_a_scroller_rooting_a_context_leaves_its_thumb_at_the_end_of_the_context() {
    // Given: the scroller roots a context, its rows are its layers
    let set = [
        (1, scroller(positioned(Some(0)))),
        (2, positioned(None)),
        (3, positioned(None)),
        (4, positioned(None)),
    ];
    let (kept, walked, boxes, stackings) = freed(&ROWS, &[4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_freed_last_row_of_a_plain_scroller_moves_its_thumb_after_the_row_left() {
    // Given: a scroller that roots no context, its rows positioned
    let set = [
        (1, scroller(Stacking::default())),
        (2, positioned(None)),
        (3, positioned(None)),
        (4, positioned(None)),
    ];
    let (kept, walked, boxes, stackings) = freed(&ROWS, &[4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_scroller_whose_rows_are_all_freed_declines() {
    // Given
    let set = [
        (1, scroller(Stacking::default())),
        (2, positioned(None)),
        (3, positioned(None)),
        (4, positioned(None)),
    ];
    let (kept, _, boxes, stackings) = freed(&ROWS, &[2, 3, 4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Err(SpliceDecline::FreedBeforeThumb), "{FIX}");
}

#[test]
fn a_thumb_put_back_after_a_box_inside_a_kept_inner_scroller_follows_the_inner_thumb() {
    // Given: row 2 holds scroller 3, whose box 4 is then the last box in
    // scroller 1 once row 5 is freed
    let parents = [None, Some(0), Some(1), Some(2), Some(3), Some(1)];
    let set = [
        (1, scroller(Stacking::default())),
        (2, positioned(None)),
        (3, scroller(Stacking::default())),
        (5, positioned(None)),
    ];
    let (kept, walked, boxes, stackings) = freed(&parents, &[5], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_thumb_put_back_after_a_box_inside_an_in_flow_inner_scroller_follows_the_inner_thumb() {
    // Given: row 2 is in flow and holds scroller 3, whose box 4 is then
    // the last box in scroller 1 once row 5 is freed
    let parents = [None, Some(0), Some(1), Some(2), Some(3), Some(1)];
    let set = [
        (1, scroller(Stacking::default())),
        (3, scroller(Stacking::default())),
        (5, positioned(None)),
    ];
    let (kept, walked, boxes, stackings) = freed(&parents, &[5], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_freed_last_row_of_a_scroller_whose_only_rows_left_are_in_flow_puts_its_thumb_after_its_flow() {
    // Given: rows 2 and 3 in flow, row 4 positioned and freed
    let set = [(1, scroller(Stacking::default())), (4, positioned(None))];
    let (kept, walked, boxes, stackings) = freed(&ROWS, &[4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_row_below_the_flow_paints_before_the_flow_left_after_a_freed_row() {
    // Given: row 3 has a negative z-index, so it paints before rows 1's
    // flow; row 4 is freed and row 2, in flow, paints last
    let set = [
        (1, scroller(Stacking::default())),
        (3, positioned(Some(-1))),
        (4, positioned(None)),
    ];
    let (kept, walked, boxes, stackings) = freed(&ROWS, &[4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Ok(walked), "{FIX}");
}

#[test]
fn a_freed_row_leaving_only_a_row_below_the_flow_declines() {
    // Given: row 2 has a negative z-index; rows 3 and 4 are freed, so the
    // last box inside paints before the flow, where the thumb's place is
    // not in the steps
    let set = [
        (1, scroller(Stacking::default())),
        (2, positioned(Some(-1))),
        (3, positioned(None)),
        (4, positioned(None)),
    ];
    let (kept, _, boxes, stackings) = freed(&ROWS, &[3, 4], &set);

    // When
    let put = put_back(
        kept,
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&boxes, &stackings),
    );

    // Then
    assert_eq!(put, Err(SpliceDecline::FreedBeforeThumb), "{FIX}");
}
