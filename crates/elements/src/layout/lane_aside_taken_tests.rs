//! A layout after a size query answered aside (`take_aside`): a block
//! list's layout at the query's share takes the lane the query filled
//! and asks no row again; at another share, after a query that
//! declined part way, or for a flex list, every row is asked. The
//! documents' counts are in `tests/lane_size_queries.rs`.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use taffy::{AvailableSpace, LayoutInput, NodeId, RunMode};

use super::tests::asked;
use super::total_tests::{ROWS, block, flex, query_at, styled_rows, wrapping_rows};
use crate::layout::tree::BoxTree;

/// The layout the column gave the list, at `width` in place of the
/// width the list was laid out at.
fn layout_at(tree: &BoxTree<'_>, list: usize, width: f32) -> LayoutInput {
    let mut asked = tree.boxes[list].asked.iter().map(|ask| ask.input);
    let mut layout = asked
        .rfind(|input| input.run_mode == RunMode::PerformLayout)
        .expect("the column laid the list out");
    layout.known_dimensions.width = Some(width);
    layout.parent_size.width = Some(width);
    layout.available_space.width = AvailableSpace::Definite(width);
    layout
}

/// The width of the first row's box, as last written.
fn first_row_width(tree: &BoxTree<'_>, list: usize) -> f32 {
    tree.boxes[tree.boxes[list].children[0]].layout.size.width
}

#[test]
fn a_block_lists_layout_at_the_querys_width_asks_no_row_again() {
    let mut doc = wrapping_rows("");
    asked(&mut doc, ROWS, |tree, list| {
        // Given: a query at 100 px, which fills a lane aside
        let query = query_at(tree, list, 100.0);
        assert_eq!(block(tree, list, query), 600.0);
        assert_eq!(tree.lane_counts.children_asked, ROWS);

        // When: the list laid out at 100 px
        let layout = layout_at(tree, list, 100.0);
        tree.lane_or_block(NodeId::from(list), layout, None);

        // Then: the rows are written 100 px wide where the lane has
        // them, and none was asked again
        assert_eq!(tree.lane_counts.children_asked, ROWS);
        assert_eq!(first_row_width(tree, list), 100.0);
        tree.lanes.assert_starts_written();
    });
}

#[test]
fn a_block_lists_layout_at_another_width_asks_every_row() {
    let mut doc = wrapping_rows("");
    asked(&mut doc, ROWS, |tree, list| {
        // Given: a query at 100 px
        let query = query_at(tree, list, 100.0);
        assert_eq!(block(tree, list, query), 600.0);

        // When: the list laid out at 150 px, another share
        let layout = layout_at(tree, list, 150.0);
        tree.lane_or_block(NodeId::from(list), layout, None);

        // Then: every row is asked again, the lane the query filled
        // not taken, or taken and built again for its other share
        assert_eq!(tree.lane_counts.children_asked, 2 * ROWS);
        assert_eq!(first_row_width(tree, list), 150.0);
        tree.lanes.assert_starts_written();
    });
}

#[test]
fn a_flex_lists_layout_at_the_querys_width_asks_every_row() {
    let mut doc = wrapping_rows("display: flex; flex-direction: column;");
    asked(&mut doc, ROWS, |tree, list| {
        // Given: a query at 100 px
        let query = query_at(tree, list, 100.0);
        assert_eq!(flex(tree, list, query), 600.0);

        // When: the list laid out at 100 px
        let layout = layout_at(tree, list, 100.0);
        tree.lane_or_flex(NodeId::from(list), layout);

        // Then: a flex lane fills itself, as before
        assert_eq!(tree.lane_counts.children_asked, 2 * ROWS);
        assert_eq!(first_row_width(tree, list), 100.0);
        tree.lanes.assert_starts_written();
    });
}

#[test]
fn a_query_that_declines_part_way_leaves_no_lane_for_the_layout_to_take() {
    // Given: the second row is empty with a top padding of the list's
    // width less 100 px, so at 100 px its margins collapse through it
    // and the lane declines there, the first row already laid out
    let more = ".row:nth-child(2) { display: block; padding-top: calc(100% - 100px); } \
                .row:nth-child(2) > .part { display: none; }";
    let mut doc = styled_rows("", more);
    asked(&mut doc, ROWS, |tree, list| {
        // and a query at 150 px, answered aside, its lane kept
        let wide = query_at(tree, list, 150.0);
        block(tree, list, wide);
        assert_eq!(tree.lane_counts.children_asked, ROWS);

        // When: a query at 100 px, which lays the first row out with a
        // part a line and then declines; then the layout at 150 px
        block(tree, list, query_at(tree, list, 100.0));
        assert_eq!(tree.lane_counts.children_asked, ROWS + 1);
        let layout = layout_at(tree, list, 150.0);
        tree.lane_or_block(NodeId::from(list), layout, None);

        // Then: every row is asked again, and the first row's second
        // part is beside its first, as at 150 px
        assert_eq!(tree.lane_counts.children_asked, 2 * ROWS + 1);
        let first = tree.boxes[list].children[0];
        let second_part = tree.boxes[first].children[1];
        let at = tree.boxes[second_part].layout.location;
        assert_eq!((at.x, at.y), (60.0, 0.0));
        tree.lanes.assert_starts_written();
    });
}
