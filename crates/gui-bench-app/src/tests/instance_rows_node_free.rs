//! The order rows mounted node-free (E712 proof mode, feature
//! `e712-node-free`) against the same rows mounted node by node: a walk
//! reaching a node-free row refuses, and each template element takes
//! its node's used style, paints its node's scene, and is laid out by
//! the same program where its node is.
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
    let roots = free.node_free_root_ids();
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
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, true));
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
        let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, true));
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

    // Then: each shown row's four cells laid out by the program, once.
    // The debug build lays every region out again in each pass, with
    // nothing shared, to check the kept records (`layout_check.rs`),
    // and the first update is two passes (`vapors-elements`
    // `layout/row_defer.rs`): the list's head row is built as its own
    // box alone in the first and in full in the second. Counted for 40
    // rows in a debug build: 320 runs in the first pass, 160 in the
    // second. The second pass is a cost of deferring rows where no
    // row is deferred: about 2.5M of the 1,376.4M instructions of a
    // node-free first mount at 3,000 rows under Callgrind (main's is
    // 1,372.1M; `docs/perf/microbench.md`).
    let rows = node_free.document.borrow().node_free_roots();
    assert!(rows > 0, "no node-free row shown\n{FIX}");
    let layouts = if cfg!(debug_assertions) { 3 } else { 1 };
    assert_eq!(
        Document::e712_program_runs_taken(),
        CELLS * rows * layouts,
        "{FIX}"
    );
}

#[cfg(feature = "e712-diag")]
#[test]
fn a_node_free_row_kept_through_a_search_step_is_not_laid_out_again() {
    // Given: rows laid out once
    let node_free = crate::app::mount_node_free(ROWS);
    refresh(&node_free);

    // When: a search step removes some rows and keeps the rest
    node_free.search.set("n".into());
    let _ = Document::e712_program_runs_taken();
    refresh(&node_free);

    // Then: a kept row answers from its last run; only the debug
    // build's fresh layout of every region (`layout_check.rs`) lays its
    // cells out again
    let rows = node_free.document.borrow().node_free_roots();
    assert!(
        rows > 0 && rows < ROWS,
        "the step kept {rows} of {ROWS} rows\n{FIX}"
    );
    let fresh = usize::from(cfg!(debug_assertions));
    assert_eq!(
        Document::e712_program_runs_taken(),
        CELLS * rows * fresh,
        "{FIX}"
    );
}
