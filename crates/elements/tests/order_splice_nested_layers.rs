//! Rows positioned with `z-index: auto` whose cells are positioned too,
//! as gui-bench's order rows are (a relative row of absolute cells, one
//! holding a relative track with an absolute fill), put in among kept
//! rows and taken out. Each positioned box below an inserted row is a
//! layer of the same stacking context, after the row in tree order, so
//! the splice puts the row's layers in one after another
//! (`order_splice_layers.rs`). A positioned box below that roots a
//! context, or is held by a box other than its parent, still declines.
//! Each case matches a full update through the oracle, and a debug
//! build compares every spliced order with one walked afresh
//! (`kept_order_check.rs`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use vapors_dom::{Dom, NodeId};
use vapors_elements::{Document, SpliceDecline, UpdateCounts};

use support::basics::{document, element, viewport};
use support::oracle::assert_matches_full;
use support::splice_page::{DECLINED_WALK, SPLICED, order};

const CSS: &str = "body { margin: 0; } \
    .list { position: relative; width: 600px; } \
    .row { position: relative; height: 24px; } \
    .cell { position: absolute; top: 2px; width: 40px; height: 20px; \
        background-color: #6366f1; } \
    .cell.second { left: 100px; } \
    .track { position: relative; width: 30px; height: 6px; background-color: #e5e7eb; } \
    .fill { position: absolute; left: 0; top: 0; width: 12px; height: 6px; \
        background-color: #22c55e; } \
    .wrap { width: 50px; height: 20px; } \
    .label { width: 30px; height: 10px; background-color: #111827; } \
    .mark { width: 4px; height: 6px; background-color: #000000; } \
    .cell.flowing { position: relative; display: block; } \
    .badge { position: absolute; right: 0; top: 0; width: 6px; height: 6px; \
        background-color: #ef4444; } \
    .raised { z-index: 1; }";

struct List {
    doc: Rc<RefCell<Document>>,
    parent: NodeId,
    rows: Vec<NodeId>,
}

/// A row: two absolute cells, the second holding a relative track with
/// a static mark and an absolute fill, then a static label. The label
/// paints in the row's run, before the cells' runs; the mark in the
/// track's run, before the fill's.
fn row(doc: &mut Document, list: NodeId, before: Option<NodeId>) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    doc.insert_before(list, row, before);
    element(doc, row, "div", "cell");
    let second = element(doc, row, "div", "cell second");
    let track = element(doc, second, "div", "track");
    element(doc, track, "div", "mark");
    element(doc, track, "div", "fill");
    element(doc, row, "div", "label");
    row
}

fn list(count: usize) -> List {
    let mut doc = document();
    doc.add_stylesheet("nested.css", CSS).expect("parses");
    let body = doc.body();
    let parent = element(&mut doc, body, "div", "list");
    let rows = (0..count).map(|_| row(&mut doc, parent, None)).collect();
    let list = List {
        doc: Rc::new(RefCell::new(doc)),
        parent,
        rows,
    };
    updated(&list);
    list
}

fn updated(list: &List) -> UpdateCounts {
    let mut doc = list.doc.borrow_mut();
    doc.update(viewport(640.0, 400.0)).expect("updates");
    doc.update_counts()
}

fn matches_full(list: &List, context: &str) {
    assert_matches_full(&list.doc, viewport(640.0, 400.0), context);
}

impl List {
    /// A new row before each of the kept rows `before`.
    fn put_before(&self, before: &[usize]) -> Vec<NodeId> {
        let mut doc = self.doc.borrow_mut();
        before
            .iter()
            .map(|&at| row(&mut doc, self.parent, Some(self.rows[at])))
            .collect()
    }

    fn take(&self, nodes: &[NodeId]) {
        let mut doc = self.doc.borrow_mut();
        for &node in nodes {
            doc.remove(node);
        }
    }
}

#[test]
fn rows_of_positioned_cells_put_in_among_kept_rows_are_spliced() {
    // Given
    let list = list(12);

    // When: rows put in before rows 1, 2, 5 and 9, as a filter shows them
    list.put_before(&[1, 2, 5, 9]);
    let counts = updated(&list);

    // Then: one splice, no walk
    assert_eq!(order(&counts), SPLICED, "{:?}", counts.splice_decline);
    assert_eq!(counts.parts_visited_kept, 0, "of {counts:#?}");
    matches_full(&list, "rows of positioned cells put in");
}

#[test]
fn rows_of_positioned_cells_put_in_and_taken_out_repeatedly_are_spliced() {
    // Given
    let list = list(12);

    for round in 0..3 {
        // When
        let put = list.put_before(&[0, 3, 4, 10]);
        let on = updated(&list);
        matches_full(&list, &format!("round {round}: rows put in"));
        list.take(&put);
        let off = updated(&list);

        // Then
        assert_eq!(
            (order(&on), order(&off)),
            (SPLICED, SPLICED),
            "round {round}: {:?} {:?}",
            on.splice_decline,
            off.splice_decline
        );
        matches_full(&list, &format!("round {round}: rows taken out"));
    }
}

#[test]
fn a_row_with_a_relative_cell_holding_an_absolute_badge_is_spliced() {
    // Given
    let list = list(8);

    // When: a new row whose cell is relative and holds an absolute badge,
    // two levels of auto layers below the row
    let new = list.put_before(&[3])[0];
    {
        let mut doc = list.doc.borrow_mut();
        let cell = element(&mut doc, new, "div", "cell flowing");
        element(&mut doc, cell, "div", "badge");
    }
    let counts = updated(&list);

    // Then
    assert_eq!(order(&counts), SPLICED, "{:?}", counts.splice_decline);
    matches_full(&list, "a relative cell holding an absolute badge");
}

#[test]
fn a_row_with_a_relative_cell_inside_a_static_box_is_spliced() {
    // Given
    let list = list(8);

    // When: the new row's first child is static and holds a relative
    // cell, a layer of the row's context found below an in-flow box
    let new = list.put_before(&[3])[0];
    {
        let mut doc = list.doc.borrow_mut();
        let first = doc.children(new)[0];
        let wrap = doc.create_element("div");
        doc.set_attribute(wrap, "class", "wrap");
        doc.insert_before(new, wrap, Some(first));
        element(&mut doc, wrap, "div", "cell flowing");
    }
    let counts = updated(&list);

    // Then
    assert_eq!(order(&counts), SPLICED, "{:?}", counts.splice_decline);
    matches_full(&list, "a relative cell inside a static box");
}

#[test]
fn a_row_whose_cell_roots_a_stacking_context_declines_as_stacked() {
    // Given
    let list = list(6);

    // When: the new row's first cell has a z-index
    let new = list.put_before(&[2])[0];
    {
        let mut doc = list.doc.borrow_mut();
        let cell = doc.children(new)[0];
        doc.set_attribute(cell, "class", "cell raised");
    }
    let counts = updated(&list);

    // Then
    assert_eq!(order(&counts), DECLINED_WALK);
    assert_eq!(counts.splice_decline, Some(SpliceDecline::InsertedStacked));
    matches_full(&list, "a cell with a z-index");
}

#[test]
fn a_row_whose_cell_is_held_by_the_row_through_a_static_box_declines_as_not_held() {
    // Given
    let list = list(6);

    // When: the new row's cell sits in a static wrapper, so the row, not
    // its parent, is its containing block
    let new = list.put_before(&[2])[0];
    {
        let mut doc = list.doc.borrow_mut();
        let wrap = element(&mut doc, new, "div", "wrap");
        element(&mut doc, wrap, "div", "cell");
    }
    let counts = updated(&list);

    // Then
    assert_eq!(order(&counts), DECLINED_WALK);
    assert_eq!(counts.splice_decline, Some(SpliceDecline::LayerNotHeld));
    matches_full(&list, "a cell held through a static box");
}
