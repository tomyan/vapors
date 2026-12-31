//! Node-free order rows through the window run's interactions: the
//! 3,000-row page mounted node-free (the proof mode), and mounted by
//! default with its rows compact, draws and hits as the page mounted
//! node by node after each step of a hover of row 1 and its leave, a
//! sort by amount and its undo, the Refunded filter and its undo, then
//! a scroll from the runner's scroll point.

use super::node_free_fling::{assert_fewer_boxes, assert_same_frame};
use crate::app::{Mounted, mount_with};
use crate::headless::{click, refresh};
use vapors_elements::Document;

const FIX: &str = "node-free rows draw and hit as the rows of nodes after each interaction; reproduce: \
    cargo nextest run -p vapors-gui-bench-app node_free_interactions (the proof mode's test with --features e712-node-free)";

const ROWS: usize = 3000;
/// The runner's points (gui-bench runner `dashboard.rs`), as the glide
/// test has them: row 1's hover and its away point, the AMOUNT title,
/// the Refunded checkbox and the scroll point.
const HOVER: [f32; 2] = [760.0, 674.0];
const AWAY: [f32; 2] = [760.0, 778.0];
const SORT: [f32; 2] = [1202.0, 574.0];
const FILTER: [f32; 2] = [949.0, 384.0];
const SCROLL_AT: [f32; 2] = [760.0, 720.0];
/// Scroll steps after the interactions: a row, a window, back.
const SCROLLS: [f32; 3] = [52.0, 800.0, -400.0];

/// One interaction on a page.
enum Step {
    Point(&'static str, [f32; 2]),
    Click(&'static str, [f32; 2]),
}

const STEPS: [Step; 6] = [
    Step::Point("hover enter row 1", HOVER),
    Step::Point("hover leave", AWAY),
    Step::Click("sort by amount", SORT),
    Step::Click("unsort", SORT),
    Step::Click("filter Refunded", FILTER),
    Step::Click("unfilter", FILTER),
];

fn apply(mounted: &Mounted, step: &Step) -> &'static str {
    match step {
        Step::Point(name, at) => {
            Document::pointer_moved(&mounted.document, *at);
            refresh(mounted);
            name
        }
        Step::Click(name, at) => {
            click(mounted, *at);
            name
        }
    }
}

#[cfg(feature = "e712-node-free")]
#[test]
fn node_free_rows_draw_and_hit_as_the_rows_of_nodes_after_each_interaction() {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);
    interactions_alike(&node_free, &control);
}

#[test]
fn default_mounted_rows_draw_and_hit_as_the_rows_of_nodes_after_each_interaction() {
    let (compact, control) = (mount_with(ROWS, true), mount_with(ROWS, false));
    refresh(&compact);
    refresh(&control);
    assert_fewer_boxes(&compact, &control);
    interactions_alike(&compact, &control);
}

/// The interactions and scrolls on `node_free` and on `control`, rows of
/// nodes, both laid out: after each, the window and hits alike.
fn interactions_alike(node_free: &Mounted, control: &Mounted) {
    assert_same_frame(node_free, control, "mounted");

    // When, Then: each interaction on both pages leaves them alike
    for step in &STEPS {
        apply(node_free, step);
        let name = apply(control, step);
        assert_same_frame(node_free, control, name);
    }
    for dy in SCROLLS {
        for mounted in [node_free, control] {
            Document::pointer_moved(&mounted.document, SCROLL_AT);
            let moved = mounted
                .document
                .borrow_mut()
                .scroll_by(SCROLL_AT, [0.0, dy]);
            assert!(
                moved,
                "scroll {dy}: the orders scroll at {SCROLL_AT:?}\n{FIX}"
            );
            refresh(mounted);
        }
        assert_same_frame(node_free, control, &format!("scroll {dy}"));
    }
}
