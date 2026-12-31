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

/// The main-tree boxes one order row lays out (its row, cells and
/// texts). 18 on main bf39075b; 14 with compact regions (E559, lead
/// E678), 2026-12-25: the span and text of the number cell and of the
/// amount cell are members of those cells' regions, held in records and
/// not as boxes, so there is no box of theirs to vacate. Their records
/// are forgotten instead, 4 members a row, counted by the regions'
/// `members_forgotten`. This pin reads only the main tree's count; that
/// vacated plus forgotten equals the count with regions off is held in
/// vapors-elements, on this row's template and not on this page, by
/// `layout/region_bench_show_tests.rs`
/// (`rows_hidden_after_the_show_forget_each_member_once`). 12 with
/// rounded pills as row items (E752), 2026-12-27: the status cell's pill
/// and its text are members too, 6 members a row forgotten. 8 with the
/// customer cell a region, 2026-12-28: its avatar (a centred text item),
/// its name and their two texts are members too, 10 members a row
/// forgotten. 1 with compact rows selected by default, 2026-12-31: an
/// order row in the window is a compact row, its root its one box, the
/// rest of the row held by its instance, so one box is vacated a row,
/// as for a row off screen.
const BOXES_PER_ORDER: usize = 1;

/// The order rows that meet the spec's window before the search. Every
/// other order row is its own box alone (E709, 2026-12-26: elements
/// `layout/row_defer.rs`), so one box of it is vacated, where 14 were.
const IN_WINDOW: usize = 4;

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
            BOXES_PER_ORDER * IN_WINDOW + (rows - IN_WINDOW),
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
