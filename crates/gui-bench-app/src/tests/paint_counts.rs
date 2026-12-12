//! Paint work counts of the benchmark's click-filter at 3000 orders (debug build, no GPU, no timing):
//! the dashboard is updated at the spec's window, then "Refunded" is clicked four times (hide, show,
//! hide, show) and each update's counts are printed. Run by hand:
//! `cargo test -p vapors-gui-bench-app --bin vapors-bench -j 4 paint_counts -- --ignored --nocapture`.
use super::support::*;
use crate::app::mount;
use vapors_elements::Document;

const ROWS: usize = 3000;
/// The benchmark's point for "Refunded".
const FILTER: [f32; 2] = [949., 384.];

#[test]
#[ignore = "prints counts; run by hand"]
fn paint_counts() {
    let mounted = mount(ROWS);
    refresh(&mounted);
    for click in 0..4 {
        Document::pointer_moved(&mounted.document, FILTER);
        Document::pointer_pressed(&mounted.document, FILTER);
        Document::pointer_released(&mounted.document, FILTER);
        refresh(&mounted);
        let c = mounted.document.borrow().update_counts();
        let kind = if click % 2 == 0 { "hide" } else { "show" };
        eprintln!(
            "COUNTS {kind} {click}: clips_redone {} parts_visited_kept {} boxes_painted {} map_entries_patched {} \
             slots_chained {} order_splices {} index_entries_moved {} boxes_moved {}",
            c.clips_redone, c.parts_visited_kept, c.boxes_painted, c.map_entries_patched, c.slots_chained,
            c.order_splices, c.index_entries_moved, c.boxes_moved
        );
    }
}
