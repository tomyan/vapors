//! Node-free rows deferred where their rows of nodes are, and a
//! deferring page drawing and answering as the full build, at first and
//! once a scroll builds deferred rows; a row whose member leaves it is
//! built.

use super::super::{Page, VIEWPORT, assert_same, both, deferred, scroll};
use super::{FIX, REACHING, ROWS, page, page_of, pages};

#[test]
fn a_node_free_row_is_deferred_where_the_same_row_of_nodes_is() {
    // Given, When
    let (free, nodes) = (page(true, true), page(false, true));

    // Then
    assert!(
        deferred(&nodes) > ROWS / 2,
        "the control's rows defer\n{FIX}"
    );
    assert_eq!(
        deferred(&free),
        deferred(&nodes),
        "the same rows defer\n{FIX}"
    );
    assert_eq!(
        free.doc.borrow().node_free_roots(),
        ROWS,
        "and each stays node-free\n{FIX}"
    );
}

#[test]
fn a_deferring_node_free_page_shows_what_the_full_build_shows() {
    // Given, When
    let (full, skip) = pages();

    // Then: boxes, padding corners and visibility of every member,
    // the hits on a grid, the hover and the focus
    assert!(deferred(&skip) > ROWS / 2, "rows are deferred\n{FIX}");
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

#[test]
fn a_node_free_row_whose_member_leaves_it_is_built_as_its_row_of_nodes_is() {
    // Given, When: each row's cell 35px above it, so the first row below
    // the window (rows 40px, the scroller 220px) shows its cell
    let full = page_of(&REACHING, true, false);
    let (skip, nodes) = (
        page_of(&REACHING, true, true),
        page_of(&REACHING, false, true),
    );
    let scene = |page: &Page| {
        format!(
            "{:?}",
            page.doc
                .borrow()
                .painted()
                .expect("updated")
                .scene()
                .to_scene()
        )
    };

    // Then: no row is deferred, as no row of nodes is, and the cells show
    assert_eq!(
        deferred(&nodes),
        0,
        "the bound refuses a member outside its row\n{FIX}"
    );
    assert_eq!(
        deferred(&skip),
        0,
        "and the node-free row's member is read\n{FIX}"
    );
    assert_eq!(scene(&full), scene(&skip), "the scenes\n{FIX}");
    assert_same(VIEWPORT, &full, &skip, "the first update");
}

#[test]
fn deferred_node_free_rows_built_by_a_scroll_show_what_the_full_build_shows() {
    // Given
    let (mut full, mut skip) = pages();

    // When, Then
    for y in [100.0, 1000.0, 0.0] {
        both(&mut full, &mut skip, &format!("a scroll to {y}"), |page| {
            scroll(page, y);
        });
    }
}
