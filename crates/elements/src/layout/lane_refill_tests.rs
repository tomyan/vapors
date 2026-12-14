//! `Lane::refill` against `Lane::new`: a lane emptied to be filled again
//! reads as a new one that kept its share and height bases.

use crate::layout::lane::Lane;
use crate::layout::lane_block_summary::{BlockChild, BlockSummary, Margins};
use crate::layout::lane_bounds::Bounds;
use crate::layout::lane_share::BlockLane;

fn row(height: f64) -> BlockSummary {
    BlockSummary::leaf(BlockChild {
        top: Margins::of(0.0),
        bottom: Margins::of(0.0),
        height,
        collapses_through: false,
        bounds: Bounds::span(0.0, height),
    })
    .expect("does not collapse through")
}

/// A lane that has held and lost children: every list and map used.
fn used() -> Lane<BlockLane> {
    let mut lane: Lane<BlockLane> = Lane::new(3.0);
    let mut previous = None;
    // enough children that the tree splits into several nodes, then most
    // taken out, so that nodes and handles are freed
    for slot in 20..420 {
        previous = Some(lane.put(slot, previous, row(10.0)));
    }
    for slot in 30..400 {
        lane.child_removed(slot, Some(slot + 1));
    }
    lane.inserted.push((700, Some(21)));
    lane.height_readers.insert(22);
    lane.relative.insert(23, 4.0);
    lane.pending.insert(24, taffy::Layout::new());
    let fractional = taffy::Layout {
        size: taffy::Size {
            width: 10.0,
            height: 10.5,
        },
        ..taffy::Layout::new()
    };
    lane.facts.note(25, &fractional, 1.0, true);
    #[cfg(debug_assertions)]
    lane.written_starts.insert(26, 1.0);
    lane.born.push(27);
    lane.all = true;
    lane
}

/// A lane's tree, handles and records after children were put in. The
/// maps are listed sorted or counted: a map that held more once lists
/// its entries in another order.
fn records(lane: &Lane<BlockLane>) -> (String, String, Vec<String>, String, [usize; 3]) {
    let mut handles: Vec<String> = (lane.handles.iter())
        .map(|pair| format!("{pair:?}"))
        .collect();
    handles.sort();
    let lists = format!("{:?}", (&lane.moved, &lane.inserted, &lane.born, lane.all));
    let held = [
        lane.pending.len(),
        lane.relative.len(),
        lane.height_readers.len(),
    ];
    (
        format!("{:?}", lane.tree),
        format!("{:?}", lane.slots),
        handles,
        lists,
        held,
    )
}

/// What a lane reads as, field by field.
fn read(lane: &Lane<BlockLane>) -> String {
    format!("{lane:?}")
}

#[test]
fn a_used_lane_refilled_reads_as_a_new_lane_that_is_not_to_lay_every_child_out() {
    // Given
    let mut lane = used();
    let mut expected: Lane<BlockLane> = Lane::new(7.0);
    expected.all = false;
    assert_ne!(read(&lane), read(&expected));

    // When
    lane.refill(7.0);

    // Then
    assert_eq!(read(&lane), read(&expected));
}

#[test]
fn a_new_lane_refilled_differs_from_new_only_in_not_laying_every_child_out() {
    // Given
    let mut lane: Lane<BlockLane> = Lane::new(2.0);
    let mut expected: Lane<BlockLane> = Lane::new(2.0);
    expected.all = false;

    // When
    lane.refill(2.0);

    // Then
    assert_eq!(read(&lane), read(&expected));
}

#[test]
fn a_refilled_lane_takes_children_as_a_new_one_does() {
    // Given
    let mut refilled = used();
    refilled.refill(3.0);
    let mut fresh: Lane<BlockLane> = Lane::new(3.0);
    fresh.all = false;

    // When: the same children are put in each
    for lane in [&mut refilled, &mut fresh] {
        let mut previous = None;
        for slot in 0..40 {
            previous = Some(lane.put(slot, previous, row(5.0)));
        }
    }

    // Then
    assert_eq!(records(&refilled), records(&fresh));
}
