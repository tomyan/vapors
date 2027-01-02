//! A hit on a node-free row's own box names the row. The proof mode's
//! refusals this file held answer now: `inner_html`, hit, cursor and
//! targets since reserved ids (`instance_rows_queries.rs`,
//! `instance_rows_pointer.rs`), the accessibility mirror since R5
//! (`instance_rows_mirror.rs`).
use super::instance_rows_order::order_row_roots;
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, refresh};
use vapors_elements::{Document, Point};

const ROWS: usize = 4;

/// The page centre of the first row's `class` element, from a control
/// mounted node by node (the node-free row paints the same scene).
fn centre_of(class: &str) -> Point {
    let control = mount_with(ROWS, false);
    refresh(&control);
    let doc = control.document.borrow();
    let node = by_class(&doc, class)[0];
    let rect = doc
        .painted()
        .expect("painted")
        .border_box(node)
        .expect("a box");
    [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]
}

/// The first node-free row's root, found without a walk the proof
/// mode refuses (`elements`, which `by_class` reads).
fn first_row(doc: &Document) -> vapors_dom::NodeId {
    order_row_roots(doc)[0]
}

/// Rows mounted node-free and painted.
fn node_free() -> Mounted {
    let mounted = crate::app::mount_node_free(ROWS);
    refresh(&mounted);
    mounted
}

#[test]
fn a_hit_on_a_node_free_rows_own_box_names_the_root() {
    // Given: a point inside the row, left of its first cell (24 px in)
    let [_, y] = centre_of("order-number");
    let mounted = node_free();
    let doc = mounted.document.borrow();
    let row = first_row(&doc);
    let left = doc
        .painted()
        .expect("painted")
        .border_box(row)
        .expect("a box")
        .x;

    // When
    let hit = doc.hit([left + 4.0, y]);

    // Then
    assert_eq!(hit, Some(row));
}
