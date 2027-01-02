//! The order rows mounted node-free (E712 proof mode, feature
//! `e712-node-free`) against the same rows mounted node by node: a walk
//! reaching a node-free row refuses, and each template element takes
//! its node's used style, paints its node's scene, and is laid out by
//! the same program where its node is.
use super::instance_rows_order::order_row_roots;
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, refresh};
use std::fmt::Write as _;
use vapors_dom::NodeId;
use vapors_elements::Document;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/instance_restyle.rs, crates/elements/src/layout/boxes_instance.rs and crates/elements/src/layout/tree_row_program.rs; reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag instance_rows";

const ROWS: usize = 40;

/// The control row's nodes in creation order (elements before their
/// children, each text part a node): the template's numbering.
pub(super) fn creation_order(doc: &Document, root: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        out.push(node);
        stack.extend(doc.children(node).into_iter().rev());
    }
    out
}

pub(super) fn assert_styles_match(node_free: &Mounted, control: &Mounted, step: &str) {
    let (free, plain) = (node_free.document.borrow(), control.document.borrow());
    let roots = order_row_roots(&free);
    let rows = by_class(&plain, "order-row");
    assert_eq!(
        roots.len(),
        rows.len(),
        "{step}: the rows shown differ\n{FIX}"
    );
    for (row, (&root, &control_row)) in roots.iter().zip(&rows).enumerate() {
        for (index, &node) in creation_order(&plain, control_row)
            .iter()
            .enumerate()
            .skip(1)
        {
            let expected = plain.tag(node).and_then(|_| plain.used_debug(node));
            let found = free.instance_used_debug(root, index);
            assert_eq!(
                found, expected,
                "{step}: row {row}, template node {index}\n{FIX}"
            );
        }
    }
}

#[test]
fn a_node_free_rows_template_elements_take_the_used_styles_their_nodes_take() {
    // Given
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);

    // Then: mounted, and after each search step
    assert_styles_match(&node_free, &control, "mounted");
    for (step, text) in [("type n", "n"), ("clear", "")] {
        node_free.search.set(text.into());
        control.search.set(text.into());
        refresh(&node_free);
        refresh(&control);
        assert_styles_match(&node_free, &control, step);
    }
}

/// The scene as `Debug` shows it, each `TextId` (an index into the
/// painted text table, numbered in cache order) replaced by what it
/// names: the layout's text and its glyphs' ids and places.
pub(super) fn scene_of(mounted: &Mounted) -> String {
    let doc = mounted.document.borrow();
    let painted = doc.painted().expect("laid out");
    let shown = format!("{:?}", painted.scene().to_scene());
    let mut out = String::with_capacity(shown.len());
    let mut rest = shown.as_str();
    while let Some(at) = rest.find("TextId(") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "TextId(".len()..];
        let end = after.find(')').expect("TextId(n)");
        let id = vapors_scene::TextId(after[..end].parse().expect("a TextId's number"));
        let layout = painted.text(id);
        let glyphs: Vec<(u32, f32, f32)> = layout.glyphs().map(|g| (g.id, g.x, g.y)).collect();
        write!(out, "Text({:?} {glyphs:?})", layout.text()).expect("a String takes any write");
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// A window height that holds every one of the [`ROWS`] rows.
const TALL: f32 = 4000.0;

/// Lays `mounted` out in a window `width` wide and [`TALL`]: a row of
/// nodes that shows no part has no cell boxes and paints no item
/// (`vapors-elements` `layout/row_defer.rs`), and a node-free row is
/// always built, so the two scenes compare where every row shows.
pub(super) fn refresh_tall(mounted: &Mounted, width: f32) {
    let viewport = vapors_elements::Viewport {
        width,
        height: TALL,
        scale: 1.0,
    };
    let mut document = mounted.document.borrow_mut();
    document.update(viewport).expect("the dashboard lays out");
}

#[test]
fn a_node_free_row_paints_the_scene_its_nodes_paint_at_each_width_and_search_step() {
    for width in [1280.0, 900.0, 600.0] {
        // Given
        let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
        refresh_tall(&node_free, width);
        refresh_tall(&control, width);

        // Then: mounted, and after each search step
        assert_eq!(
            scene_of(&node_free),
            scene_of(&control),
            "mounted at {width}\n{FIX}"
        );
        for (step, text) in [("type n", "n"), ("clear", "")] {
            node_free.search.set(text.into());
            control.search.set(text.into());
            refresh_tall(&node_free, width);
            refresh_tall(&control, width);
            assert_eq!(
                scene_of(&node_free),
                scene_of(&control),
                "{step} at {width}\n{FIX}"
            );
        }
    }
}

/// An order row's cells in the row program's form: number, customer,
/// status, amount.
#[cfg(feature = "e712-diag")]
const CELLS: usize = 4;

/// The order rows whose border box meets their list's window, as the
/// last paint has them: the viewport cut by the `.content` scroller's
/// box. A node-free row outside it is its own box alone and runs no
/// program (vapors-elements `layout/row_defer.rs`).
#[cfg(feature = "e712-diag")]
fn rows_in_window(mounted: &Mounted) -> Vec<NodeId> {
    let doc = mounted.document.borrow();
    let painted = doc.painted().expect("painted");
    let content = by_class(&doc, "content")[0];
    let clip = painted.border_box(content).expect("the scroller has a box");
    let top = clip.y.max(0.0);
    let bottom = (clip.y + clip.height).min(crate::dashboard::WINDOW.1);
    let meets = |row: &NodeId| {
        painted
            .border_box(*row)
            .is_some_and(|rect| rect.y < bottom && rect.y + rect.height > top)
    };
    by_class(&doc, "order-row")
        .into_iter()
        .filter(meets)
        .collect()
}

/// The program runs of a row built in an update: once, and once more in
/// a debug build, which lays every region out again in each pass, with
/// nothing shared, to check the kept records (`layout_check.rs`).
#[cfg(feature = "e712-diag")]
const BUILT_RUNS: usize = if cfg!(debug_assertions) { 2 } else { 1 };

/// The program runs of a row built before and kept: the debug build's
/// fresh layout alone.
#[cfg(feature = "e712-diag")]
const KEPT_RUNS: usize = if cfg!(debug_assertions) { 1 } else { 0 };

#[cfg(feature = "e712-diag")]
#[test]
fn a_node_free_rows_cells_in_the_row_programs_form_are_laid_out_by_the_program() {
    // Given: each order row holds four cells in the program's form,
    // the number, the customer (its avatar a centred text item), the
    // status (its pill a program item) and the amount (a node-built
    // row's region roots there)
    let node_free = crate::app::mount_node_free(ROWS);
    let _ = Document::e712_program_runs_taken();

    // When
    refresh(&node_free);

    // Then: the four cells of each row in the window laid out by the
    // program. The first update is two passes: the first defers every
    // order row, none being built yet, and runs no program; the settle
    // finds the rows meeting the window and the second builds them
    // (vapors-elements `layout/row_defer.rs`). Counted on 2026-12-29 in
    // a debug build at 40 rows: 4 rows in the window, 0 runs in the
    // first pass and 32 (4 cells, 4 rows, 2 runs) in the second; before
    // node-free rows deferred, all 40 were built and it was 480.
    let window = rows_in_window(&node_free).len();
    assert!(
        window > 0 && window < ROWS,
        "{window} of {ROWS} rows in the window: rows outside it defer\n{FIX}"
    );
    assert_eq!(
        super::instance_rows_order::order_rows(&node_free.document.borrow()),
        ROWS,
        "every row stays node-free\n{FIX}"
    );
    assert_eq!(
        Document::e712_program_runs_taken(),
        CELLS * window * BUILT_RUNS,
        "{FIX}"
    );
}

#[cfg(feature = "e712-diag")]
#[test]
fn a_node_free_row_kept_through_a_search_step_is_not_laid_out_again() {
    // Given: rows laid out once
    let node_free = crate::app::mount_node_free(ROWS);
    refresh(&node_free);
    let before = rows_in_window(&node_free);

    // When: a search step removes some rows and keeps the rest
    node_free.search.set("n".into());
    let _ = Document::e712_program_runs_taken();
    refresh(&node_free);

    // Then: a row in the window that was built before answers from its
    // last run (only the debug build's fresh layout runs its program);
    // a row that enters the window is built and runs it. Counted on
    // 2026-12-29 in a debug build at 40 rows: 17 rows kept, 4 in the
    // window after the step, 1 of them built before and 3 entering:
    // 4 cells times (1 + 3 times 2) is 28, in one pass. Before node-free
    // rows deferred every kept row was built: 4 times 17 is 68.
    let rows = super::instance_rows_order::order_rows(&node_free.document.borrow());
    assert!(
        rows > 0 && rows < ROWS,
        "the step kept {rows} of {ROWS} rows\n{FIX}"
    );
    let after = rows_in_window(&node_free);
    assert!(
        !after.is_empty() && after.len() < rows,
        "{} of {rows} kept rows in the window: rows outside it defer\n{FIX}",
        after.len()
    );
    let kept = after.iter().filter(|row| before.contains(row)).count();
    let entered = after.len() - kept;
    assert!(
        kept > 0 && entered > 0,
        "{kept} rows kept in the window and {entered} entered: the step must show both, or \
         reuse and building go unchecked\n{FIX}"
    );
    assert_eq!(
        Document::e712_program_runs_taken(),
        CELLS * (kept * KEPT_RUNS + entered * BUILT_RUNS),
        "{kept} rows kept in the window, {entered} entered\n{FIX}"
    );
}
