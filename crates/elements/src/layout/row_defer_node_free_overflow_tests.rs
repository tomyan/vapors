//! The negative control of the region-marked cells: a cell low enough
//! in the row that its pill's line, as the row bound reads it, ends
//! below the row (42px of a 40px row). No row defers, as a row of
//! nodes or node-free, and the bound reads the boxes below the row.

use vapors_dom::StyleKey;
use vapors_dom::instance::{Template, TemplateNode};

use super::super::super::{Page, deferred};
use super::super::{ROWS, page_of};
use super::{REGION_CELL, regioned_nodes};

/// The region cell at top 22px.
static LOW_CELL: StyleKey = StyleKey {
    site: "crates/elements/tests/row_defer_node_free.wisp:7",
    classes: &["fregionlow"],
    ..REGION_CELL
};

static LOW_NODES: [TemplateNode; 6] = regioned_nodes(&LOW_CELL);

static OVERFLOWING: Template = Template {
    site: "crates/elements/tests/row_defer_node_free_low.wisp",
    nodes: &LOW_NODES,
};

#[test]
fn rows_whose_region_marked_cell_overflows_the_row_defer_in_neither_mode_refused_by_the_bound() {
    // Given, When
    let (free, nodes) = (
        page_of(&OVERFLOWING, true, true),
        page_of(&OVERFLOWING, false, true),
    );

    // Then
    let bound = |page: &Page| {
        let doc = page.doc.borrow();
        let bound = doc
            .row_bound(page.rows[ROWS - 1])
            .expect("the row is bounded");
        (bound.boxes, bound.height)
    };
    assert_eq!((deferred(&nodes), deferred(&free)), (0, 0), "no row defers");
    for page in [&nodes, &free] {
        assert_eq!(
            bound(page),
            ([0.0, 42.0], 40.0),
            "the last row's boxes reach 42px of its 40px, which the bound refuses"
        );
    }
}
