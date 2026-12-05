//! What makes an earlier ask stand for a new one (`stands_for`): the
//! documents' counts are in `tests/resize_oof_reuse.rs` and
//! `tests/resize_oof_fallback.rs`.

use taffy::{
    AvailableSpace, LayoutInput, LayoutOutput, Line, RequestedAxis, RunMode, Size, SizingMode,
};

use super::stands_for;
use crate::layout::asked::Asked;

/// A size query as Taffy asks an out-of-flow box: the height known,
/// `available` px of width in a containing block `parent` px wide.
fn query(available: f32, parent: f32) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::ContentSize,
        axis: RequestedAxis::Both,
        known_dimensions: Size {
            width: None,
            height: Some(19.0),
        },
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: Size {
            width: Some(parent),
            height: Some(20.0),
        },
        available_space: Size {
            width: AvailableSpace::Definite(available),
            height: AvailableSpace::Definite(20.0),
        },
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// The layout that follows a query: both dimensions known.
fn layout(width: f32, available: f32, parent: f32) -> LayoutInput {
    let mut input = query(available, parent);
    input.run_mode = RunMode::PerformLayout;
    input.known_dimensions.width = Some(width);
    input
}

/// `input` asked outside a block context and answered `width` wide.
fn answered(input: LayoutInput, width: f32) -> Asked {
    let size = Size {
        width,
        height: 19.0,
    };
    Asked::of(input, false, &LayoutOutput::from_outer_size(size))
}

#[test]
fn a_query_answered_narrower_than_both_widths_stands() {
    // Given: 60 px answered in 392
    let earlier = answered(query(392.0, 400.0), 60.0);

    // When, Then
    assert!(stands_for(&earlier, &query(592.0, 600.0)));
    assert!(stands_for(&earlier, &query(61.0, 69.0)));
}

#[test]
fn a_query_whose_answer_reaches_either_width_does_not_stand() {
    // Given, When, Then: the new width is the answer's, or less
    let earlier = answered(query(392.0, 400.0), 60.0);
    assert!(!stands_for(&earlier, &query(60.0, 68.0)));
    assert!(!stands_for(&earlier, &query(40.0, 48.0)));

    // and an answer that filled the width it was given
    let filled = answered(query(40.0, 48.0), 40.0);
    assert!(!stands_for(&filled, &query(592.0, 600.0)));
}

#[test]
fn a_query_at_the_same_available_width_stands_whatever_it_answered() {
    // Given: no room at either width, in containing blocks of two widths
    let earlier = answered(query(0.0, 400.0), 120.0);

    // When, Then
    assert!(stands_for(&earlier, &query(0.0, 500.0)));
}

#[test]
fn a_layout_of_the_same_known_size_stands_and_of_another_does_not() {
    // Given
    let earlier = answered(layout(60.0, 392.0, 400.0), 60.0);

    // When, Then
    assert!(stands_for(&earlier, &layout(60.0, 40.0, 48.0)));
    assert!(!stands_for(&earlier, &layout(80.0, 592.0, 600.0)));
}

#[test]
fn an_ask_that_differs_elsewhere_does_not_stand() {
    // Given
    let earlier = answered(query(392.0, 400.0), 60.0);
    let mut taller_block = query(592.0, 600.0);
    taller_block.parent_size.height = Some(30.0);
    let mut more_height = query(592.0, 600.0);
    more_height.available_space.height = AvailableSpace::Definite(30.0);
    let mut max_content = query(592.0, 600.0);
    max_content.available_space.width = AvailableSpace::MaxContent;

    // When, Then
    for (case, input) in [
        ("the parent's height", taller_block),
        ("the available height", more_height),
        ("an indefinite available width", max_content),
        ("a layout for a query", layout(60.0, 592.0, 600.0)),
    ] {
        assert!(!stands_for(&earlier, &input), "{case}");
    }
}

#[test]
fn an_ask_inside_a_block_context_or_with_no_recorded_answer_does_not_stand() {
    // Given
    let in_block = Asked {
        in_block: true,
        ..answered(query(392.0, 400.0), 60.0)
    };
    let disowned = Asked {
        answered: None,
        ..answered(query(392.0, 400.0), 60.0)
    };

    // When, Then
    assert!(!stands_for(&in_block, &query(592.0, 600.0)));
    assert!(!stands_for(&disowned, &query(592.0, 600.0)));
}
