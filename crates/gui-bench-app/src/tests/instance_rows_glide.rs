//! The window run's sequence over deferred node-free rows (a release
//! build panicked at its glide in `region_paint.rs`, a region root
//! painted with no standing record): idle, a hover of row 1, a sort and
//! its undo, the Refunded filter and its undo, then a finger glide down
//! at 800 px/s for 1 s at 144 Hz from the runner's scroll point. Each
//! frame updates both pages; the node-free page must draw in the window
//! what the page of nodes draws, at the same offset.

use crate::app::{Mounted, mount_node_free, mount_with};
use crate::dashboard::WINDOW;
use crate::headless::{by_class, click, refresh};
use vapors_elements::Document;

const FIX: &str = "deferred node-free rows built by a scroll after a sort and a filter stand as their regions \
    (elements layout/keep.rs lends no answer across a change of region, layout/region_held.rs); reproduce: cargo nextest run -p vapors-gui-bench-app \
    --features e712-node-free instance_rows_glide";

/// Rows enough that the glide's 800 px ends far above the last.
const ROWS: usize = 300;
/// The runner's points (gui-bench runner `dashboard.rs`): row 1's
/// hover and its away point, the AMOUNT title, the Refunded checkbox,
/// and the scroll point.
const HOVER: [f32; 2] = [760.0, 674.0];
const AWAY: [f32; 2] = [760.0, 778.0];
const SORT: [f32; 2] = [1202.0, 574.0];
const FILTER: [f32; 2] = [949.0, 384.0];
const SCROLL_AT: [f32; 2] = [760.0, 720.0];
/// 800 px/s at 144 Hz for 1 s.
const FRAMES: usize = 144;
const STEP: f32 = 800.0 / 144.0;
/// Frames between view comparisons, and after the last.
const COMPARE_EVERY: usize = 24;

fn hover(mounted: &Mounted) {
    for at in [HOVER, AWAY] {
        Document::pointer_moved(&mounted.document, at);
        refresh(mounted);
    }
}

fn prepared(mounted: &Mounted) {
    refresh(mounted);
    hover(mounted);
    for at in [SORT, SORT, FILTER, FILTER] {
        click(mounted, at);
    }
    Document::pointer_moved(&mounted.document, SCROLL_AT);
    refresh(mounted);
}

/// The scene's items that reach into the window, each text by its
/// string, origin and glyph colours.
fn in_window(mounted: &Mounted) -> Vec<String> {
    let doc = mounted.document.borrow();
    let painted = doc.painted().expect("painted");
    let shown = |item: &vapors_scene::Item| {
        let at = item.bounds();
        at.bottom > 0.0 && at.top < WINDOW.1 && at.right > 0.0 && at.left < WINDOW.0
    };
    let line = |item: &vapors_scene::Item| match item {
        vapors_scene::Item::Text { text, origin, .. } => {
            let layout = painted.text(*text);
            let colours: Vec<String> = layout.glyphs().map(|g| format!("{:?}", g.color)).collect();
            format!("Text {:?} at {origin:?} colours {colours:?}", layout.text())
        }
        other => format!("{other:?}"),
    };
    let items = painted.scene().items().map(|(item, _)| item);
    let lines: Vec<String> = items
        .filter(|item| shown(item))
        .map(|item| line(&item))
        .collect();
    assert!(
        lines.iter().any(|line| line.starts_with("Text ")),
        "the window draws text\n{FIX}"
    );
    lines
}

fn assert_same_view(node_free: &Mounted, control: &Mounted, frame: usize) {
    let offset = |m: &Mounted| {
        let doc = m.document.borrow();
        let content = by_class(&doc, "content")[0];
        doc.scroll_offset(content)
    };
    assert_eq!(
        offset(node_free),
        offset(control),
        "frame {frame}: offset\n{FIX}"
    );
    assert_eq!(
        in_window(node_free),
        in_window(control),
        "frame {frame}: the window\n{FIX}"
    );
}

#[test]
fn a_glide_after_a_sort_and_a_filter_builds_deferred_node_free_rows_as_the_rows_of_nodes_show() {
    // Given: both pages through the window run's steps before its glide
    let (node_free, control) = (mount_node_free(ROWS), mount_with(ROWS, false));
    prepared(&node_free);
    prepared(&control);
    assert_same_view(&node_free, &control, 0);

    // When, Then: each glide frame scrolls and updates both
    for frame in 1..=FRAMES {
        for mounted in [&node_free, &control] {
            let moved = mounted
                .document
                .borrow_mut()
                .scroll_by(SCROLL_AT, [0.0, STEP]);
            assert!(
                moved,
                "frame {frame}: the orders scroll at {SCROLL_AT:?}\n{FIX}"
            );
            refresh(mounted);
        }
        if frame % COMPARE_EVERY == 0 {
            assert_same_view(&node_free, &control, frame);
        }
    }
}
