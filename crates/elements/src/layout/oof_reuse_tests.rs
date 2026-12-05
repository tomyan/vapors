//! Which earlier asks are alike a new one (`alike`), the probe, and
//! the Taffy the rule was read against. What makes an ask evidence
//! needs the box's max-content width, so it is tested on documents:
//! `tests/resize_oof_reuse.rs`, `resize_oof_fallback.rs` and
//! `resize_oof_widen.rs`.

use taffy::{
    AvailableSpace, LayoutInput, LayoutOutput, Line, RequestedAxis, RunMode, Size, SizingMode,
};

use super::{alike, definite, probe};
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
fn an_ask_that_differs_in_its_two_widths_alone_is_alike() {
    // Given
    let earlier = answered(query(392.0, 400.0), 60.0);

    // When, Then: a query for a query, a layout for a layout
    assert!(alike(&earlier, &query(592.0, 600.0)));
    let laid = answered(layout(60.0, 392.0, 400.0), 60.0);
    assert!(alike(&laid, &layout(60.0, 40.0, 48.0)));
}

#[test]
fn an_ask_that_differs_elsewhere_is_not_alike() {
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
        (
            "a layout of another known width",
            layout(80.0, 592.0, 600.0),
        ),
    ] {
        assert!(!alike(&earlier, &input), "{case}");
    }
    let laid = answered(layout(60.0, 392.0, 400.0), 60.0);
    assert!(!alike(&laid, &layout(80.0, 592.0, 600.0)));
}

#[test]
fn an_ask_inside_a_block_context_or_at_an_indefinite_width_is_not_alike() {
    // Given
    let in_block = Asked {
        in_block: true,
        ..answered(query(392.0, 400.0), 60.0)
    };
    let probed = answered(probe(&query(392.0, 400.0)), 60.0);

    // When, Then
    assert!(!alike(&in_block, &query(592.0, 600.0)));
    assert!(!alike(&probed, &query(592.0, 600.0)));
}

#[test]
fn the_probe_is_the_same_at_every_width_of_the_containing_block() {
    // Given, When
    let (narrow, wide) = (probe(&query(92.0, 100.0)), probe(&query(592.0, 600.0)));

    // Then: one ask, at a max-content width, so Taffy's cache keeps it
    assert_eq!(narrow, wide);
    assert_eq!(definite(&narrow), None);
    assert_eq!(narrow.parent_size.height, Some(20.0));
}

/// The workspace's manifest, which pins Taffy.
const MANIFEST: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"));

#[test]
fn the_rule_was_read_against_this_taffy() {
    // Given, When, Then
    assert!(
        MANIFEST.contains(r#"taffy = { version = "=0.15.1""#),
        "Taffy is no longer pinned to 0.15.1 in Cargo.toml. `layout/oof_reuse.rs` rests on \
         two properties read in 0.15.1's source (docs/plans/resize-keeps-styles.md, 7.3): a \
         box that answered its max-content width at one definite width, with room, answers it \
         at any other with room (compute/flexbox.rs `determine_container_main_size`, \
         compute/block.rs, compute/leaf.rs); and a layout with both dimensions known reads \
         the available width and the parent size only for the box's own percentages. Read \
         both in the new version, then name it here. Reproduce: cargo nextest run -p \
         vapors-elements -E 'test(/the_rule_was_read_against_this_taffy/)'"
    );
}
