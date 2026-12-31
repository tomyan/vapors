//! Node-free order rows on the benchmark's fling: the 3,000-row page
//! mounted node-free (`mount_node_free`, the proof mode), and mounted
//! by default with its rows compact, draws and hits each frame as the
//! page mounted node by node, and its window shows rows
//! (text from at least `ROWS_SHOWN` rows), so an empty window on both
//! pages cannot pass.

use crate::app::{Mounted, mount_with};
use crate::headless::{centre_of, refresh};
use vapors_elements::Document;

const FIX: &str = "node-free rows on a fling draw, hit and update as the rows of nodes; reproduce: cargo nextest run -p vapors-gui-bench-app \
    node_free_fling (the proof mode's test with --features e712-node-free)";

/// The benchmark's row count, so the fling runs over the list as the
/// benchmark has it (off-screen rows deferred where the build defers).
const ROWS: usize = 3000;
/// The first frames of the benchmark's fling, large
/// steps that bring whole windows of new rows in.
const STEPS: [f32; 6] = [1685.0, 1601.0, 770.0, 2545.0, 1355.0, 1287.0];
/// The spec's window, CSS px.
const WINDOW: (f32, f32) = (1280.0, 800.0);
/// Text items an order row draws: number, initials, name, status, amount.
const ROW_TEXTS: usize = 5;
/// Rows wholly in the window below the chart at 52 px a row, at least.
const ROWS_SHOWN: usize = 4;
/// Points the hits are compared at: each cell's x, every 13 px down.
const HIT_XS: [f32; 6] = [40.0, 150.0, 200.0, 460.0, 620.0, 1200.0];
const HIT_STEP: f32 = 13.0;

/// The scene's items that reach into the window, each text by its
/// string, origin and glyph colours.
pub(super) fn in_window(mounted: &Mounted) -> Vec<String> {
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
    painted
        .scene()
        .items()
        .map(|(item, _)| item)
        .filter(|item| shown(item))
        .map(|item| line(&item))
        .collect()
}

/// What each hit point answers: the element's class and its parent's,
/// so node ids (reserved on one page, arena on the other) don't enter.
pub(super) fn hits(mounted: &Mounted) -> Vec<String> {
    let doc = mounted.document.borrow();
    let class = |doc: &Document, node| doc.attribute(node, "class").unwrap_or("").to_string();
    let mut answers = Vec::new();
    let mut y = HIT_STEP / 2.0;
    while y < WINDOW.1 {
        for x in HIT_XS {
            let answer = doc.hit([x, y]).map(|node| {
                let parent = doc.parent(node).map(|p| class(&doc, p)).unwrap_or_default();
                format!("{} < {parent}", class(&doc, node))
            });
            answers.push(format!("({x}, {y}): {answer:?}"));
        }
        y += HIT_STEP;
    }
    answers
}

pub(super) fn assert_same_frame(node_free: &Mounted, control: &Mounted, step: &str) {
    let shown = in_window(node_free);
    let texts = shown
        .iter()
        .filter(|line| line.starts_with("Text "))
        .count();
    assert!(
        texts >= ROWS_SHOWN * ROW_TEXTS,
        "{step}: the node-free window draws {texts} texts, under {} for {ROWS_SHOWN} rows\n{FIX}",
        ROWS_SHOWN * ROW_TEXTS
    );
    assert_eq!(shown, in_window(control), "{step}: the window\n{FIX}");
    assert_eq!(hits(node_free), hits(control), "{step}: the hits\n{FIX}");
}

/// Whether `compact`'s first layout built fewer boxes than `control`'s:
/// its order rows in the window mounted as compact rows, one box each.
pub(super) fn assert_fewer_boxes(compact: &Mounted, control: &Mounted) {
    let built = |mounted: &Mounted| mounted.document.borrow().update_counts().boxes_built;
    let (few, many) = (built(compact), built(control));
    assert!(
        few < many,
        "the default page built {few} boxes, rows of nodes {many}: its rows are not compact\n{FIX}"
    );
}

#[cfg(feature = "e712-node-free")]
#[test]
fn node_free_rows_on_the_fling_draw_and_hit_as_the_rows_of_nodes() {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);
    fling_alike(&node_free, &control);
}

#[test]
fn default_mounted_rows_on_the_fling_draw_and_hit_as_the_rows_of_nodes() {
    let (compact, control) = (mount_with(ROWS, true), mount_with(ROWS, false));
    refresh(&compact);
    refresh(&control);
    assert_fewer_boxes(&compact, &control);
    fling_alike(&compact, &control);
}

/// The fling's frames on `node_free` and on `control`, rows of nodes,
/// both laid out: each frame's window and hits alike.
fn fling_alike(node_free: &Mounted, control: &Mounted) {
    // Given: the pointer at the benchmark's scroll point
    let at = centre_of(&control, "order-row", 2);
    assert_same_frame(node_free, control, "mounted");

    // When, Then: each fling frame scrolls and updates both pages alike
    for (frame, dy) in STEPS.into_iter().enumerate() {
        for mounted in [node_free, control] {
            let moved = mounted.document.borrow_mut().scroll_by(at, [0.0, dy]);
            assert!(
                moved,
                "frame {}: the orders scroll at {at:?}\n{FIX}",
                frame + 1
            );
            refresh(mounted);
        }
        assert_same_frame(node_free, control, &format!("fling frame {}", frame + 1));
    }
}
