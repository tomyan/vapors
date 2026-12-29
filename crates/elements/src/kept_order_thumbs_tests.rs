use taffy::Style;
use vapors_dom::NodeId;

use super::put_back;
use crate::layout::{Content, LayoutBox};
use crate::paint_order::Stacking;
use crate::paint_order::Step::{Box, Outline, Thumb};
use crate::splice_decline::SpliceDecline;
use crate::stacking::Stackings;

/// Boxes whose parents are `parents` (box 0 the root, `None`).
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

/// Box 1 scrolls; boxes 2, 3 and 4 are its rows.
const PARENTS: [Option<usize>; 5] = [None, Some(0), Some(1), Some(1), Some(1)];

/// Box 1 scrolls and roots no context; the rest are positioned with
/// `z-index: auto`, so each row paints in a layer after the scroller.
fn stackings() -> Stackings {
    let row = Stacking {
        positioned: true,
        ..Stacking::default()
    };
    let scroller = Stacking {
        scrolls: true,
        ..Stacking::default()
    };
    Stackings::from_slots(vec![
        Some(Stacking::default()),
        Some(scroller),
        Some(row),
        Some(row),
        Some(row),
    ])
}

#[test]
fn a_thumb_before_rows_put_in_after_it_moves_after_the_last_of_them() {
    // Given: rows 3 and 4 put in (label 0) after the thumb
    let steps = vec![Box(0), Box(1), Box(2), Thumb(1), Box(3), Box(4), Outline(4)];
    let labels = vec![10, 20, 30, 40, 0, 0, 0];
    let mut removed = Vec::new();

    // When
    let (steps, labels, runs) = put_back(
        (steps, labels),
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&tree(&PARENTS), &stackings()),
        &mut removed,
    )
    .expect("puts back");

    // Then
    let want = vec![Box(0), Box(1), Box(2), Box(3), Box(4), Thumb(1), Outline(4)];
    assert_eq!(steps, want);
    assert_eq!(labels, vec![10, 20, 30, 0, 0, 0, 0]);
    assert_eq!(runs, vec![3..7]);
    assert_eq!(removed, vec![(40, Thumb(1))]);
}

#[test]
fn a_thumb_after_a_freed_row_moves_back_after_the_last_row_left() {
    // Given: row 4, which the thumb followed, taken out
    let steps = vec![
        Box(0),
        Box(1),
        Box(2),
        Outline(2),
        Box(3),
        Outline(3),
        Thumb(1),
    ];
    let labels = vec![10, 20, 30, 35, 40, 45, 60];
    let mut removed = Vec::new();

    // When
    let (steps, labels, runs) = put_back(
        (steps, labels),
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&tree(&PARENTS), &stackings()),
        &mut removed,
    )
    .expect("puts back");

    // Then
    let want = vec![
        Box(0),
        Box(1),
        Box(2),
        Outline(2),
        Box(3),
        Thumb(1),
        Outline(3),
    ];
    assert_eq!(steps, want);
    assert_eq!(labels, vec![10, 20, 30, 35, 40, 0, 45]);
    assert_eq!(runs, vec![5..6]);
    assert_eq!(removed, vec![(60, Thumb(1))]);
}

#[test]
fn a_thumb_already_after_the_last_box_inside_its_container_stays() {
    // Given
    let steps = vec![Box(0), Box(1), Box(2), Box(3), Thumb(1), Box(4), Outline(4)];
    let (labels, mut removed) = (vec![10, 20, 30, 40, 50, 0, 0], Vec::new());
    let parents = [None, Some(0), Some(1), Some(1), Some(0)];

    // When
    let (out, labels, runs) = put_back(
        (steps.clone(), labels),
        &[(1, SpliceDecline::FreedBeforeThumb)],
        (&tree(&parents), &stackings()),
        &mut removed,
    )
    .expect("puts back");

    // Then
    assert_eq!(out, steps);
    assert_eq!(labels, vec![10, 20, 30, 40, 50, 0, 0]);
    assert_eq!(runs, vec![5..7]);
    assert_eq!(removed, Vec::new());
}
