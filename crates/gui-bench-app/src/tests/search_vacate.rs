//! Typing a search that matches no order removes every order row in one
//! shallow rebuild of the rows' list: the rows' boxes are vacated in place,
//! not taken out subtree by subtree, and the boxes left match a fresh
//! layout of the same search.

use super::work_counts::{FEW, MANY, Pins, assert_same_boxes};
use crate::app::{Mounted, mount};
use crate::headless::refresh;

const PINS: Pins = Pins {
    constants: "BOXES_PER_ORDER",
    file: "search_vacate.rs",
    filter: "search_vacate",
};

/// The boxes one order row lays out (its row, cells and texts).
const BOXES_PER_ORDER: usize = 18;

/// The dashboard of `rows` orders laid out, then `query` typed.
fn typed(rows: usize, query: &str) -> Mounted {
    let mounted = mount(rows);
    refresh(&mounted);
    mounted.search.set(query.into());
    refresh(&mounted);
    mounted
}

#[test]
fn typing_a_search_that_hides_every_order_vacates_each_orders_boxes() {
    for rows in [FEW, MANY] {
        // Given, When: no customer's name holds a z
        let mounted = typed(rows, "z");

        // Then
        let counts = mounted.document.borrow().update_counts();
        assert_eq!(
            counts.boxes_vacated,
            BOXES_PER_ORDER * rows,
            "at {rows} orders the hidden rows' boxes were not vacated in place; \
             run `cargo nextest run -p vapors-gui-bench-app search_vacate`"
        );
    }
}

#[test]
fn typing_a_search_that_hides_every_order_leaves_a_fresh_layouts_boxes() {
    for rows in [FEW, MANY] {
        // Given
        let fresh = mount(rows);
        fresh.search.set("z".into());
        refresh(&fresh);

        // When
        let changed = typed(rows, "z");

        // Then
        assert_same_boxes(&PINS, "typing z", &changed, &fresh);
    }
}
