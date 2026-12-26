//! The E712 proof mode's refusals (E716 review P1 to P3): a query that
//! would answer for a node-free row's descendants, which have no node,
//! panics naming the query and the row's root, never answers empty or
//! with the root in a descendant's place.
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
    doc.node_free_root_ids()[0]
}

/// Rows mounted node-free and painted.
fn node_free() -> Mounted {
    let mounted = crate::app::mount_node_free(ROWS);
    refresh(&mounted);
    mounted
}

#[test]
#[should_panic(expected = "Document::inner_html reached")]
fn inner_html_over_a_node_free_row_refuses() {
    // Given
    let mounted = node_free();
    let doc = mounted.document.borrow();
    let row = first_row(&doc);

    // When
    let _ = doc.inner_html(row);
}

#[test]
#[should_panic(expected = "Document::inner_html reached")]
fn inner_html_of_a_page_holding_node_free_rows_refuses() {
    // Given
    let mounted = node_free();
    let doc = mounted.document.borrow();

    // When
    let _ = doc.inner_html(doc.body());
}

#[test]
#[should_panic(expected = "Document::ax_mirror_attach reached")]
fn attaching_the_accessibility_mirror_over_node_free_rows_refuses() {
    // Given
    let mounted = node_free();

    // When
    let _ = mounted.document.borrow_mut().ax_mirror_attach("a test");
}

#[test]
#[should_panic(expected = "Document::hit reached")]
fn a_hit_on_a_node_free_rows_descendant_refuses() {
    // Given
    let at = centre_of("order-number");
    let mounted = node_free();

    // When
    let _ = mounted.document.borrow().hit(at);
}

#[test]
#[should_panic(expected = "Document::cursor reached")]
fn the_cursor_over_a_node_free_rows_descendant_refuses() {
    // Given
    let at = centre_of("order-number");
    let mounted = node_free();

    // When
    let _ = mounted.document.borrow().cursor(at);
}

#[test]
#[should_panic(expected = "Document::hit reached")]
fn a_pointer_event_on_a_node_free_rows_descendant_refuses() {
    // Given
    let at = centre_of("order-number");
    let mounted = node_free();

    // When: its target would be the descendant
    Document::tapped(&mounted.document, at);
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

#[test]
#[should_panic(expected = "Document::mount_instance made")]
fn a_node_free_row_mounted_while_the_accessibility_mirror_is_attached_refuses() {
    // Given: every row searched away, then the mirror attached
    let mounted = node_free();
    mounted.search.set("z".into());
    refresh(&mounted);
    let _taker = mounted.document.borrow_mut().ax_mirror_attach("a test");

    // When: clearing the search mounts the rows again
    mounted.search.set(String::new());
}
