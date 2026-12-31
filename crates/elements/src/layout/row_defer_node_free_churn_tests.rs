//! Node-free rows in a list inside each row of an outer list. While an
//! outer row's wrapper is in flow the outer row is no row
//! (`row_defer_list.rs` `only_absolute_children`), and the inner list,
//! clipped by the outer one, defers its rows off screen. With the
//! wrapper made absolute the outer rows off screen defer and forget the
//! inner rows deferred under them (`row_defer_moves.rs` `forget_under`).
//! A row forgotten so is no longer checked on each pass
//! (`row_defer_written.rs`), whether or not it is freed.
//!
//! An inner list in an absolute box would need a clip of its own to be a
//! list (`x_clipped` stops at an unclipped box out of flow), and a clip
//! below a row refuses the row (`row_bound_form.rs`): no fixture has
//! the inner rows deferred under an outer row that may defer at once.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_text::FontSystem;

use super::super::{Page, VIEWPORT, both};
use super::{FIX, KEYED, SCOPE, TEMPLATE, div, record};
use crate::document::Document;

/// The fewest element children a list has (`row_defer_list.rs`
/// `MIN_ROWS`, private to it). The test checks it: no outer row defers
/// and the inner rows do only if both containers are lists.
const MIN_ROWS: usize = 16;
/// Inner rows a list of them has: one list each.
const INNER: usize = MIN_ROWS;
const CYCLES: usize = 3;
/// An outer row whose wrapper holds 16 node-free rows of 40px, in flow
/// or, under `.abs`, absolute; the row as tall as the wrapper, since a
/// row whose boxes reach past its own height is not deferred
/// (`row_defer_decide.rs` `reach_of`).
const CSS: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .orow { position: relative; height: 640px; } \
    .abs .iscroll { position: absolute; top: 0; left: 0; width: 300px; }";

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

/// The list's rows freed and [`MIN_ROWS`] new ones mounted in their
/// place, from cycle `cycle`'s records, their wrappers in flow.
fn remount(page: &mut Page, cycle: usize) {
    let mut doc = page.doc.borrow_mut();
    doc.set_attribute(page.list, "class", "list");
    for row in page.rows.drain(..) {
        doc.remove(row);
    }
    let base = cycle * MIN_ROWS * INNER;
    page.rows = (0..MIN_ROWS)
        .map(|at| outer_row(&mut doc, page.list, base + at * INNER))
        .collect();
}

/// A page of the outer list, its wrappers in flow, with every box built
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

/// The wrappers made absolute, so the outer rows may defer, over two
/// updates.
fn wrappers_absolute(full: &mut Page, skip: &mut Page) {
    both(full, skip, "the wrappers made absolute", |page| {
        let list = page.list;
        page.doc
            .borrow_mut()
            .set_attribute(list, "class", "list abs");
    });
    both(full, skip, "an update after it", |_| {});
}

fn outer_deferred(page: &Page) -> usize {
    let doc = page.doc.borrow();
    page.rows
        .iter()
        .filter(|row| doc.is_deferred(**row))
        .count()
}

#[test]
fn inner_node_free_rows_forgotten_when_their_outer_row_defers_are_not_kept_as_checked() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    let inner_deferred = skip.doc.borrow().deferred_rows();
    assert_eq!(outer_deferred(&skip), 0, "no outer row defers\n{FIX}");
    assert!(
        inner_deferred > INNER,
        "inner rows defer: {inner_deferred}\n{FIX}"
    );

    // When: the outer rows made deferrable, then freed and mounted afresh
    // with their wrappers in flow, cycle after cycle
    for cycle in 0..CYCLES {
        wrappers_absolute(&mut full, &mut skip);
        let (outer, all) = (outer_deferred(&skip), skip.doc.borrow().deferred_rows());
        assert!(outer > 0, "the outer rows defer: {outer}\n{FIX}");
        assert!(
            all < inner_deferred,
            "the inner rows no longer defer: {all} of {inner_deferred}\n{FIX}"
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
