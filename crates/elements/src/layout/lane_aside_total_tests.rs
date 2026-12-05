//! The lane kept from a size query answered aside: a later size query
//! is answered from its total only when made from the same share and
//! height bases, for a lane of each kind, and a block list's layout
//! takes it for its own only at the same share. The documents' counts are in
//! `tests/lane_size_queries.rs`.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use taffy::{AvailableSpace, LayoutInput, NodeId, RunMode};
use vapors_text::FontSystem;

use super::tests::{asked, content_query};
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::tree::BoxTree;

const ROWS: usize = 30;

/// A list of [`ROWS`] rows in a flex column, the list styled `list`
/// too; each row two 60 px parts that wrap: 10 px high where 120 px
/// fit, else 20 px.
fn wrapping_rows(list: &str) -> Document {
    let css = format!(
        "body {{ margin: 0; display: flex; flex-direction: column; height: 200px; }} \
         .list {{ flex: none; {list} }} \
         .row {{ flex: none; display: flex; flex-wrap: wrap; }} \
         .part {{ flex: none; width: 60px; height: 10px; }}"
    );
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = element(&mut doc, body, "list", None);
    for _ in 0..ROWS {
        let row = element(&mut doc, list, "row", None);
        element(&mut doc, row, "part", None);
        element(&mut doc, row, "part", None);
    }
    doc.add_stylesheet("page.css", &css).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// The list as a block container, and as a flex column: a lane of
/// each kind, with the ask that reaches it.
const KINDS: [(&str, &str, Ask); 2] = [
    ("block", "", block),
    (
        "flex column",
        "display: flex; flex-direction: column;",
        flex,
    ),
];

type Ask = fn(&mut BoxTree<'_>, usize, LayoutInput) -> f32;

fn block(tree: &mut BoxTree<'_>, list: usize, query: LayoutInput) -> f32 {
    let output = tree.lane_or_block(NodeId::from(list), query, None);
    output.size.height
}

fn flex(tree: &mut BoxTree<'_>, list: usize, query: LayoutInput) -> f32 {
    tree.lane_or_flex(NodeId::from(list), query).size.height
}

/// The column's height query of the list, at `width` in place of the
/// width the list was laid out at.
fn query_at(tree: &BoxTree<'_>, list: usize, width: f32) -> LayoutInput {
    let mut query = content_query(&tree.boxes, list);
    query.known_dimensions.width = Some(width);
    query.parent_size.width = Some(width);
    query.available_space.width = AvailableSpace::Definite(width);
    query
}

#[test]
fn a_query_at_the_same_width_is_answered_without_asking_a_row() {
    for (kind, list_css, height) in KINDS {
        let mut doc = wrapping_rows(list_css);
        asked(&mut doc, ROWS, |tree, list| {
            // Given: a query at another width than the lane was written at
            let query = query_at(tree, list, 100.0);
            assert_eq!(height(tree, list, query), 600.0, "{kind}");
            let once = tree.lane_counts.children_asked;
            assert_eq!(once, ROWS, "{kind}");

            // When: the same asked under min-content space along the column
            let mut again = query;
            again.available_space.height = AvailableSpace::MinContent;
            let answer = height(tree, list, again);

            // Then
            assert_eq!(answer, 600.0, "{kind}");
            assert_eq!(tree.lane_counts.children_asked, once, "{kind}");
        });
    }
}

#[test]
fn a_query_at_another_width_is_not_answered_from_the_kept_total() {
    for (kind, list_css, height) in KINDS {
        let mut doc = wrapping_rows(list_css);
        asked(&mut doc, ROWS, |tree, list| {
            // Given: a total kept from a query at 100 px, each row two lines
            let narrow = query_at(tree, list, 100.0);
            assert_eq!(height(tree, list, narrow), 600.0, "{kind}");

            // When: a query at 150 px, where each row is one line
            let wide = query_at(tree, list, 150.0);
            let answer = height(tree, list, wide);

            // Then: asked of the rows again, and back again at 100 px
            assert_eq!(answer, 300.0, "{kind}");
            assert_eq!(height(tree, list, narrow), 600.0, "{kind}");
            tree.lanes.assert_starts_written();
        });
    }
}

/// The layout the column gave the list, at `width` in place of the
/// width the list was laid out at.
fn layout_at(tree: &BoxTree<'_>, list: usize, width: f32) -> LayoutInput {
    let asked = tree.boxes[list].asked.iter().map(|ask| ask.input);
    let mut layout = asked
        .filter(|input| input.run_mode == RunMode::PerformLayout)
        .last()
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

        // Then: the lane the query filled is not the layout's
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
