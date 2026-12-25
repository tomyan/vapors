//! After a size query answered aside at the written lane's share with
//! other height bases, a block lane takes the height bases its leaves
//! were made with for unknown (`Lane::heights_unknown_after_aside_at`), so its next fill lays
//! out again the children that read them. The document this comes from
//! is in `tests/lane_edit_readers.rs`.
#![allow(clippy::float_cmp)] // whole pixels, compared exactly

use taffy::{NodeId, RunMode, Size};
use vapors_text::FontSystem;

use super::tests::{asked, content_query};
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::tree::BoxTree;

const ROWS: usize = 30;

/// A list 100 px high in a flex column, of [`ROWS`] rows styled `row`,
/// each a column of two parts whose second takes the height the first
/// leaves.
fn rows_styled(row: &str) -> Document {
    let css = format!(
        "body {{ margin: 0; display: flex; flex-direction: column; height: 200px; }} \
         .list {{ height: 100px; flex-shrink: 0; }} \
         .row {{ display: flex; flex-direction: column; {row} }} \
         .part {{ flex: none; height: 10px; }} \
         .part:last-child {{ flex: 1 1 0px; }}"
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

/// The size of the second part of the list's first row.
fn second_part(tree: &BoxTree<'_>, list: usize) -> Size<f32> {
    let row = tree.boxes[list].children[0];
    tree.boxes[tree.boxes[row].children[1]].layout.size
}

/// The list laid out as its parent laid it out, with its cached layout
/// gone, as for a box built again: the lane's fill runs. The lane
/// children asked by it.
fn laid_out_again(tree: &mut BoxTree<'_>, list: usize) -> usize {
    let mut asks = tree.boxes[list].asked.iter().map(|ask| ask.input);
    let layout = asks
        .rfind(|input| input.run_mode == RunMode::PerformLayout)
        .expect("the column laid the list out");
    tree.boxes[list].clear_answers();
    let before = tree.lane_counts.children_asked;
    tree.lay_out(NodeId::from(list), layout, None);
    tree.lane_counts.children_asked - before
}

#[test]
fn a_layout_after_a_query_with_other_height_bases_lays_the_readers_out_again() {
    // Given: every row at least half the list, its second part 40 px
    let mut doc = rows_styled("min-height: 50%;");
    asked(&mut doc, ROWS, |tree, list| {
        let written = second_part(tree, list);
        assert_eq!(written.height, 40.0, "50 px less the first part");

        // When: the column's content-size query of the list, which has
        // no height for a row's percentage, answered aside; then the
        // list's layout
        let query = content_query(&tree.boxes, list);
        tree.lane_or_block(NodeId::from(list), query, None);
        // 10 px is what was observed, not derived
        assert_eq!(second_part(tree, list).height, 10.0, "as the query laid it");
        let asked = laid_out_again(tree, list);

        // Then: each row asked again, its own lane asking its first
        // part before it declines at the growing second; the part as
        // the list's layout has it
        assert_eq!(asked, 2 * ROWS);
        assert_eq!(second_part(tree, list), written);
        tree.lanes.assert_starts_written();
    });
}

#[test]
fn a_layout_after_such_a_query_asks_no_row_that_reads_no_height() {
    // Given: rows of 20 px, none reading the list's height
    let mut doc = rows_styled("height: 20px;");
    asked(&mut doc, ROWS, |tree, list| {
        let written = second_part(tree, list);

        // When
        let query = content_query(&tree.boxes, list);
        tree.lane_or_block(NodeId::from(list), query, None);
        let asked = laid_out_again(tree, list);

        // Then
        assert_eq!(asked, 0);
        assert_eq!(second_part(tree, list), written);
        tree.lanes.assert_starts_written();
    });
}
