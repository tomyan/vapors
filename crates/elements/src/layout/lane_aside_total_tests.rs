//! The lane kept from a size query answered aside: a later size query
//! is answered from its total only when made from the same share and
//! height bases, for a lane of each kind. A layout taking the kept
//! lane is in `lane_aside_taken_tests.rs`. The documents' counts are in
//! `tests/lane_size_queries.rs`.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use taffy::{AvailableSpace, LayoutInput, NodeId};
use vapors_text::FontSystem;

use super::tests::{asked, content_query};
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::tree::BoxTree;

pub(super) const ROWS: usize = 30;

/// A list of [`ROWS`] rows in a flex column, the list styled `list`
/// too; each row two 60 px parts that wrap: 10 px high where 120 px
/// fit, else 20 px.
pub(super) fn wrapping_rows(list: &str) -> Document {
    styled_rows(list, "")
}

/// [`wrapping_rows`] with `more` CSS after the page's.
pub(super) fn styled_rows(list: &str, more: &str) -> Document {
    let css = format!(
        "body {{ margin: 0; display: flex; flex-direction: column; height: 200px; }} \
         .list {{ flex: none; {list} }} \
         .row {{ flex: none; display: flex; flex-wrap: wrap; }} \
         .part {{ flex: none; width: 60px; height: 10px; }} {more}"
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

pub(super) fn block(tree: &mut BoxTree<'_>, list: usize, query: LayoutInput) -> f32 {
    let output = tree.lane_or_block(NodeId::from(list), query, None);
    output.size.height
}

pub(super) fn flex(tree: &mut BoxTree<'_>, list: usize, query: LayoutInput) -> f32 {
    tree.lane_or_flex(NodeId::from(list), query).size.height
}

/// The column's height query of the list, at `width` in place of the
/// width the list was laid out at.
pub(super) fn query_at(tree: &BoxTree<'_>, list: usize, width: f32) -> LayoutInput {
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
