//! Rows positioned with `z-index: auto` whose cells are positioned too,
//! put in among kept rows and taken out, drawn by a real
//! [`ElementsApp`](crate::ElementsApp): the kept paint order is spliced
//! (`vapors_elements`' `order_splice_layers.rs`), not walked, and every
//! frame equals a full draw of the same state.

use std::{cell::RefCell, rc::Rc};

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::ElementsApp;
use crate::gpu_hover_tests::{draw, full_draw};

const SIZE: u32 = 96;
const CSS: &str = "body { margin: 0; } \
    .row { position: relative; height: 8px; } \
    .cell { position: absolute; top: 1px; left: 2px; width: 20px; height: 6px; \
        background-color: #6366f1; } \
    .cell.second { left: 40px; background-color: #f59e0b; } \
    .fill { position: absolute; left: 0; top: 0; width: 8px; height: 6px; \
        background-color: #22c55e; }";

/// A row: two absolute cells, the second holding an absolute fill.
fn row(doc: &mut Document, before: Option<NodeId>) -> NodeId {
    let body = doc.body();
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    doc.insert_before(body, row, before);
    for class in ["cell", "cell second"] {
        let cell = doc.create_element("div");
        doc.set_attribute(cell, "class", class);
        doc.append(row, cell);
    }
    let second = doc.children(row)[1];
    let fill = doc.create_element("div");
    doc.set_attribute(fill, "class", "fill");
    doc.append(second, fill);
    row
}

fn page() -> (Rc<RefCell<Document>>, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("rows.css", CSS).expect("parses");
    let rows = (0..10).map(|_| row(&mut doc, None)).collect();
    (Rc::new(RefCell::new(doc)), rows)
}

/// Rows put in before the kept rows `before`, in `doc`.
fn put_before(doc: &Rc<RefCell<Document>>, rows: &[NodeId], before: &[usize]) -> Vec<NodeId> {
    let mut doc = doc.borrow_mut();
    before
        .iter()
        .map(|&at| row(&mut doc, Some(rows[at])))
        .collect()
}

fn take(doc: &Rc<RefCell<Document>>, nodes: &[NodeId]) {
    let mut doc = doc.borrow_mut();
    for &node in nodes {
        doc.remove(node);
    }
}

#[test]
fn gpu_rows_of_positioned_cells_put_in_and_taken_out_are_spliced_and_equal_full_draws() {
    // Given
    let gpu = gpu();
    let ((doc, rows), (twin, twin_rows)) = (page(), page());
    let mut app = ElementsApp::new(doc.clone());
    draw(&mut app, &gpu, SIZE);

    // When: rows put in before rows 1, 4 and 7, then taken out
    let put = put_before(&doc, &rows, &[1, 4, 7]);
    let twin_put = put_before(&twin, &twin_rows, &[1, 4, 7]);
    let shown = draw(&mut app, &gpu, SIZE);
    let shown_counts = doc.borrow().update_counts();
    let shown_full = full_draw(&twin, &gpu, SIZE);
    take(&doc, &put);
    take(&twin, &twin_put);
    let hidden = draw(&mut app, &gpu, SIZE);
    let hidden_full = full_draw(&twin, &gpu, SIZE);

    // Then: the put-in frame spliced, and both frames equal full draws
    assert_eq!(
        (shown_counts.order_splices, shown_counts.splices_declined),
        (1, 0),
        "{:?}",
        shown_counts.splice_decline
    );
    assert!(shown == shown_full, "rows put in differ from a full draw");
    assert!(
        hidden == hidden_full,
        "rows taken out differ from a full draw"
    );
}
