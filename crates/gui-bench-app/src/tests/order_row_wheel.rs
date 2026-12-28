//! A wheel over an order row's cell content scrolls the list,
//! each cell's content a region member (the number, the avatar, the
//! name, the status pill, the amount), and a click there hits inside
//! the cell.

use crate::headless::{by_class, rect, with_rows};

const FIX: &str = "a scroll over a region member goes to its root's scroll chain (elements scrolling.rs `scroll_chain`); reproduce with cargo nextest run -p vapors-gui-bench-app order_row_wheel";

/// A point `across` px into the first `class` cell at mid height.
fn point_in(
    doc: &vapors_elements::Document,
    class: &str,
    across: f32,
) -> ([f32; 2], vapors_dom::NodeId) {
    let cell = by_class(doc, class)[0];
    let [x, y, _, h] = rect(doc, cell);
    ([x + across, y + h / 2.0], cell)
}

#[test]
fn a_wheel_over_a_cells_content_scrolls_the_list_and_a_hit_there_is_inside_the_cell() {
    // Given: the dashboard with more orders than fit
    let mounted = with_rows(80);
    let doc = mounted.document.borrow();
    let list = by_class(&doc, "content").first().copied();
    let at_edge = doc.scroll_target(point_in(&doc, "order-row", 2.0).0, [0.0, 40.0]);
    assert!(
        list.is_some(),
        "the dashboard's content scrolls the orders; {FIX}"
    );
    assert_eq!(
        at_edge, list,
        "a wheel over a row's edge scrolls the content; {FIX}"
    );

    for (class, across) in [
        ("c-number", 5.0),
        ("c-status", 15.0),
        ("c-customer", 14.0),
        ("c-customer", 60.0),
        ("c-amount", 100.0),
    ] {
        // When
        let (point, cell) = point_in(&doc, class, across);
        let hit = doc.hit(point);
        let target = doc.scroll_target(point, [0.0, 40.0]);

        // Then
        let mut inside = hit;
        while let Some(node) = inside {
            if node == cell {
                break;
            }
            inside = doc.parent(node);
        }
        assert_eq!(
            inside,
            Some(cell),
            "{class}: the hit at {point:?} is {hit:?}, not in the cell; {FIX}"
        );
        assert_eq!(
            target, list,
            "{class}: a wheel at {point:?} (hit {hit:?}) scrolls the list; {FIX}"
        );
    }
}
