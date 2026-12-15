use super::{Declined, LayerWalk, parts};
use crate::layout::LayoutBox;
use crate::paint_order::{Stacking, Stackings};

#[test]
fn a_run_is_cut_where_positioned_and_in_flow_slots_meet() {
    // Given: slots 0, 1 in flow, 2, 3 positioned, 4 in flow
    let positioned = Stacking {
        positioned: true,
        ..Stacking::default()
    };
    let stackings = Stackings::from_slots(vec![
        Some(Stacking::default()),
        Some(Stacking::default()),
        Some(positioned),
        Some(positioned),
        Some(Stacking::default()),
    ]);

    // When
    let cut = parts(&stackings, &[0, 1, 2, 3, 4], 0..5);

    // Then
    assert_eq!(cut, vec![(0..2, false), (2..4, true), (4..5, false)]);
}

/// Slots 0..=7: 0 the owner; 1 a positioned layer holding 2 and 3 in flow, 3 holding 4; 5 a
/// positioned box under 2, holding 6 in flow; 7 a second positioned layer under the owner.
fn tree() -> (Vec<LayoutBox>, Stackings) {
    let mut boxes: Vec<LayoutBox> = (0..8).map(|_| LayoutBox::vacant()).collect();
    for (parent, children) in [
        (0, vec![1, 7]),
        (1, vec![2, 3]),
        (2, vec![5]),
        (3, vec![4]),
        (5, vec![6]),
    ] {
        boxes[parent].children = children;
    }
    let flow = Stacking::default();
    let layer = Stacking {
        positioned: true,
        ..Stacking::default()
    };
    let stackings = Stackings::from_slots(
        [flow, layer, flow, flow, flow, layer, flow, layer]
            .map(Some)
            .to_vec(),
    );
    (boxes, stackings)
}

fn runs(walk: &LayerWalk) -> Vec<Vec<(usize, usize)>> {
    walk.runs().map(<[(usize, usize)]>::to_vec).collect()
}

#[test]
fn a_layer_s_runs_are_its_own_flow_then_each_positioned_descendant_s() {
    // Given
    let (boxes, stackings) = tree();
    let mut walk = LayerWalk::default();

    // When
    walk.layer(&boxes, &stackings, 0, 1)
        .expect("an auto layer its owner holds");

    // Then: the layer with its in-flow boxes in tree order, each with its parent; then the
    // positioned box met on the way, with its own
    assert_eq!(
        runs(&walk),
        vec![vec![(1, 0), (2, 1), (3, 1), (4, 3)], vec![(5, 2), (6, 5)]]
    );
}

#[test]
fn a_second_layer_walked_with_the_same_lists_holds_only_its_own_runs() {
    // Given: a walk that has walked the first layer
    let (boxes, stackings) = tree();
    let mut walk = LayerWalk::default();
    walk.layer(&boxes, &stackings, 0, 1).expect("walks");

    // When
    walk.layer(&boxes, &stackings, 0, 7).expect("walks");

    // Then
    assert_eq!(runs(&walk), vec![vec![(7, 0)]]);
    // and the first again gives what it gave
    walk.layer(&boxes, &stackings, 0, 1).expect("walks");
    assert_eq!(runs(&walk).len(), 2);
}

#[test]
fn a_new_child_that_is_not_an_auto_layer_is_declined() {
    // Given: slot 2 is in flow, not positioned
    let (boxes, stackings) = tree();
    let mut walk = LayerWalk::default();

    // When
    let declined = walk.layer(&boxes, &stackings, 1, 2);

    // Then
    assert!(matches!(declined, Err(Declined::InsertedStacked)));
}

#[test]
#[should_panic(expected = "were left to visit by an earlier walk")]
fn a_walk_given_boxes_left_to_visit_is_refused() {
    // Given: a visiting list that an earlier walk did not empty
    let (boxes, stackings) = tree();
    let mut open = vec![(4, 3)];

    // When
    let _ = super::flow_and_stacked(
        &boxes,
        &stackings,
        (1, &[2, 3]),
        (&mut open, &mut Vec::new()),
    );
}
