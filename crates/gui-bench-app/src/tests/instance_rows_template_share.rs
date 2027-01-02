//! Node-free order rows (the proof mode): a template element styled
//! from the inputs of one already styled (its template and index, its
//! parent's computed and used styles, the toggles and bound values of its
//! own slots) takes that element's kept styles, so each distinct input
//! is styled once; and through every step each row's styles and the
//! scene are those of the rows mounted node by node.
use super::instance_rows_node_free::{assert_styles_match, refresh_tall, scene_of};
use super::instance_rows_order::{order_row_roots, order_rows, other_template_inputs};
use crate::app::{Mounted, mount_node_free, mount_with};
use crate::dashboard::WINDOW;
use crate::headless::{centre_of, refresh};
use std::collections::HashSet;
use vapors_elements::Document;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/instance_restyle_share.rs and crates/elements/src/style/template_share.rs; reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-diag template_share";

const ROWS: usize = 40;

/// More than an order row's template nodes.
const NODES: usize = 64;

/// The shown rows' template elements, and their distinct inputs.
fn elements_and_inputs(mounted: &Mounted) -> (usize, usize) {
    let held = mounted.document.borrow();
    let doc = &*held;
    let roots = order_row_roots(doc);
    let each = roots
        .iter()
        .flat_map(|&root| (1..NODES).filter_map(move |at| doc.instance_element_inputs(root, at)));
    let inputs: Vec<String> = each.collect();
    let distinct: HashSet<&String> = inputs.iter().collect();
    (inputs.len(), distinct.len())
}

/// The kept template entries beyond those the sidebar's regions hold.
fn row_entries(mounted: &Mounted) -> usize {
    let doc = mounted.document.borrow();
    doc.node_free_template_entries() - other_template_inputs(&doc)
}

/// Updates after the rows went: each sweep of the share tables drops
/// the styles no element or entry holds, and an entry holds its
/// parent's style, so a row's styles go one template level a sweep.
const SWEEPS: usize = 8;

/// Removes every row, releases what the document held for them, as the
/// app's idle reclaim does, and updates [`SWEEPS`] times.
fn remove_every_row(mounted: &Mounted) {
    mounted.search.set("z".into());
    refresh(mounted);
    let rows = order_rows(&mounted.document.borrow());
    assert_eq!(rows, 0, "z left rows\n{FIX}");
    for _ in 0..100 {
        let _ = vapors_signals::reclaim(usize::MAX);
        if !mounted.document.borrow_mut().reclaim(usize::MAX) {
            break;
        }
    }
    for _ in 0..SWEEPS {
        refresh(mounted);
    }
}

#[test]
fn a_cleared_search_styles_each_distinct_element_input_once() {
    // Given: every row removed, and with them their kept styles
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    remove_every_row(&mounted);
    let _ = Document::e712_template_styles_taken();

    // When
    mounted.search.set(String::new());
    refresh(&mounted);

    // Then
    let (elements, inputs) = elements_and_inputs(&mounted);
    assert!(
        inputs < elements,
        "{elements} elements of {inputs} inputs: none repeats\n{FIX}"
    );
    assert_eq!(
        Document::e712_template_styles_taken(),
        (inputs, elements - inputs),
        "(styled, shared) for {elements} elements of {inputs} inputs\n{FIX}"
    );
}

#[test]
fn kept_element_styles_end_with_the_rows_that_hold_them() {
    // Given
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    let (_, inputs) = elements_and_inputs(&mounted);
    assert_eq!(
        row_entries(&mounted),
        inputs,
        "one kept entry per distinct input\n{FIX}"
    );

    // When
    remove_every_row(&mounted);

    // Then
    assert_eq!(
        row_entries(&mounted),
        0,
        "entries kept with no row shown\n{FIX}"
    );
}

#[test]
fn rows_restyled_at_another_window_width_take_the_entries_kept_before() {
    // Given: rows styled at one width, kept through a resize
    let mounted = mount_node_free(ROWS);
    refresh(&mounted);
    crate::headless::refresh_at(&mounted, 900.0);
    let restyled = mounted.document.borrow().update_counts().elements_restyled;
    assert_eq!(
        restyled, 0,
        "the resize restyled: nothing here was kept\n{FIX}"
    );

    // When: a search step restyles every row at the new width
    mounted.search.set("n".into());
    crate::headless::refresh_at(&mounted, 900.0);
    mounted.search.set(String::new());
    crate::headless::refresh_at(&mounted, 900.0);

    // Then
    let (_, inputs) = elements_and_inputs(&mounted);
    assert_eq!(
        row_entries(&mounted),
        inputs,
        "one kept entry per distinct input\n{FIX}"
    );
}

/// One step's edit, given to both mounts.
fn apply(step: &str, mounted: &Mounted, sort: [f32; 2], row: [f32; 2]) {
    let click = |at| {
        Document::pointer_moved(&mounted.document, at);
        Document::pointer_pressed(&mounted.document, at);
        Document::pointer_released(&mounted.document, at);
    };
    match step {
        "type-n" => mounted.search.set("n".into()),
        "type-z" => mounted.search.set("z".into()),
        "clear" => mounted.search.set(String::new()),
        "sort-on" | "sort-off" => click(sort),
        "pill-off" => mounted.controls.shown[1].set(false),
        "pill-on" => mounted.controls.shown[1].set(true),
        "hover-row" => Document::pointer_moved(&mounted.document, row),
        other => panic!("unknown step {other}"),
    }
}

#[test]
fn shared_template_styles_match_the_rows_mounted_node_by_node_through_each_step() {
    // Given
    // laid out where every row shows: a row of nodes off screen is
    // deferred and paints nothing, a node-free row is built
    // (`refresh_tall`), so the two scenes compare whole
    let (node_free, control) = (mount_node_free(ROWS), mount_with(ROWS, false));
    refresh_tall(&node_free, WINDOW.0);
    refresh_tall(&control, WINDOW.0);
    let (sort, row) = (
        centre_of(&control, "sort", 0),
        centre_of(&control, "order-row", 3),
    );
    let steps = [
        "type-n",
        "clear",
        "sort-on",
        "sort-off",
        "pill-off",
        "pill-on",
        "hover-row",
        "type-z",
        "clear",
    ];
    for step in steps {
        // When
        apply(step, &node_free, sort, row);
        apply(step, &control, sort, row);
        refresh_tall(&node_free, WINDOW.0);
        refresh_tall(&control, WINDOW.0);

        // Then
        assert_styles_match(&node_free, &control, step);
        let scene = scene_of(&node_free);
        let texts = scene.matches("Text(").count();
        eprintln!("{step}: {texts} texts compared");
        assert!(texts > 0, "{step}: the compared scene draws text\n{FIX}");
        assert_eq!(scene, scene_of(&control), "{step}\n{FIX}");
    }
}
