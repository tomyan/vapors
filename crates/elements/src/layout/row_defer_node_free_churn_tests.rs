//! Node-free rows in a clipped list inside each row of an outer
//! container. While the container has fewer rows than a list needs
//! (`row_defer_list.rs` `MIN_ROWS`), the inner lists' rows off their
//! window defer. One row more makes the container a list: its rows off
//! screen defer and forget the inner rows deferred under them
//! (`row_defer_moves.rs` `forget_under`). A row forgotten so is no longer
//! checked on each pass (`check_instances`), whether or not it is freed.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_text::FontSystem;

use super::super::{Page, VIEWPORT, both};
use super::{FIX, KEYED, SCOPE, TEMPLATE, div, record};
use crate::document::Document;

/// The fewest element children a list has (`row_defer_list.rs`
/// `MIN_ROWS`, private to it). The test checks it: the inner rows defer
/// only if their containers are lists, and the outer rows only if one
/// row more makes theirs one.
const MIN_ROWS: usize = 16;
/// Inner rows a list of them has: one list each.
const INNER: usize = MIN_ROWS;
const CYCLES: usize = 3;
/// An outer row 200px tall holds a list clipped to 80px: 2 of its 40px
/// node-free rows show, the rest defer while the container is no list.
const CSS: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .orow { position: relative; height: 200px; } \
    .iscroll { position: absolute; top: 0; left: 0; width: 300px; height: 80px; overflow: hidden; }";

/// An outer row appended to `list`, holding [`INNER`] node-free rows
/// with records from `first` on.
fn outer_row(doc: &mut Document, list: NodeId, first: usize) -> NodeId {
    let row = div(doc, list, "orow");
    let inner = div(doc, row, "iscroll");
    for at in first..first + INNER {
        let root = doc.mount_instance(&TEMPLATE, record(at));
        doc.append(inner, root);
    }
    row
}

/// The container's rows freed and `MIN_ROWS - 1` new ones mounted in
/// their place, from cycle `cycle`'s records.
fn remount(page: &mut Page, cycle: usize) {
    let mut doc = page.doc.borrow_mut();
    for row in page.rows.drain(..) {
        doc.remove(row);
    }
    let base = cycle * MIN_ROWS * INNER;
    page.rows = (0..MIN_ROWS - 1)
        .map(|at| outer_row(&mut doc, page.list, base + at * INNER))
        .collect();
}

/// A page of a container one row short of a list, with every box built
/// or rows deferred; updated once.
fn page(defer: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    doc.add_style(CompiledSheet::for_tests(SCOPE, KEYED));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    doc.add_stylesheet("churn.css", CSS).expect("parses");
    doc.defer_rows(defer);
    let mut page = Page {
        doc: Rc::new(RefCell::new(doc)),
        scroller,
        list,
        rows: Vec::new(),
    };
    remount(&mut page, 0);
    page.doc.borrow_mut().update(VIEWPORT).expect("updates");
    page
}

/// One row added, making the container a list, over two updates.
fn made_a_list(full: &mut Page, skip: &mut Page, cycle: usize) {
    let first = (cycle * MIN_ROWS + MIN_ROWS - 1) * INNER;
    both(full, skip, "a row added", |page| {
        let row = outer_row(&mut page.doc.borrow_mut(), page.list, first);
        page.rows.push(row);
    });
    both(full, skip, "an update after it", |_| {});
}

#[test]
fn inner_node_free_rows_forgotten_when_their_outer_row_defers_are_not_kept_as_checked() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    let inner_deferred = skip.doc.borrow().deferred_rows();
    assert!(
        inner_deferred > INNER,
        "inner rows defer: {inner_deferred}\n{FIX}"
    );

    // When: the container made a list, then its rows freed and mounted
    // afresh one short, cycle after cycle
    for cycle in 0..CYCLES {
        made_a_list(&mut full, &mut skip, cycle);
        let deferred = skip.doc.borrow().deferred_rows();
        assert!(
            (1..inner_deferred).contains(&deferred),
            "the outer rows defer, in place of the inner rows' {inner_deferred}: {deferred}\n{FIX}"
        );
        both(&mut full, &mut skip, "the rows mounted afresh", |page| {
            remount(page, cycle + 1);
        });
        both(&mut full, &mut skip, "an update after it", |_| {});
    }

    // Then: every row noted as holding instances is a deferred row
    let doc = skip.doc.borrow();
    assert_eq!(
        doc.instanced_not_deferred(),
        0,
        "rows forgotten as deferred stay noted, checked each pass and never dropped\n{FIX}"
    );
}
