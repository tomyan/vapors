//! The row holding each written instance (`row_defer_held.rs`) when a
//! deferred row is no instance but holds one below its root: rows that
//! wrap an absolutely placed instance, one of them decided again with
//! another instance in place of the one it held. A write left unmarked
//! is refused naming the wrapping row.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_text::FontSystem;

use super::super::{Page, VIEWPORT, both};
use super::written::{panic_of, written_unmarked};
use super::{FIX, KEYED, ROWS, SCOPE, TEMPLATE, div, record};
use crate::document::Document;

const WRAP_CSS: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .wrap { position: relative; height: 40px; } \
    .wrap > .frow { position: absolute; top: 0; left: 0; width: 300px; }";

/// A list of `ROWS` rows, each wrapping one instance, with every box
/// built (`defer` false) or its off-screen rows deferred.
fn page(defer: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    doc.add_style(CompiledSheet::for_tests(SCOPE, KEYED));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    let rows = (0..ROWS).map(|at| wrapping(&mut doc, list, at)).collect();
    doc.add_stylesheet("wrap.css", WRAP_CSS).expect("parses");
    doc.defer_rows(defer);
    doc.update(VIEWPORT).expect("updates");
    let doc = Rc::new(RefCell::new(doc));
    Page {
        doc,
        scroller,
        list,
        rows,
    }
}

fn wrapping(doc: &mut Document, list: NodeId, at: usize) -> NodeId {
    let row = div(doc, list, "wrap");
    let root = doc.mount_instance(&TEMPLATE, record(at));
    doc.append(row, root);
    row
}

/// The instance root row `at` wraps.
fn instance(page: &Page, at: usize) -> NodeId {
    page.doc.borrow().children(page.rows[at])[0]
}

/// The deferred row holding the instance at `root`.
fn holder(page: &Page, root: NodeId) -> Option<NodeId> {
    page.doc
        .borrow()
        .row_defer
        .rows
        .borrow()
        .deferred
        .holder_of(root)
}

/// Both pages, the last row's instance replaced by a new one, which is
/// made before the old one is freed and so has another id; the old and
/// new roots on the deferring page.
fn replaced(full: &mut Page, skip: &mut Page) -> (NodeId, NodeId) {
    let old = instance(skip, ROWS - 1);
    both(full, skip, "the last row's instance replaced", |page| {
        let old = instance(page, ROWS - 1);
        let mut doc = page.doc.borrow_mut();
        let new = doc.mount_instance(&TEMPLATE, record(ROWS));
        doc.insert_before(page.rows[ROWS - 1], new, Some(old));
        doc.remove(old);
    });
    (old, instance(skip, ROWS - 1))
}

#[test]
fn a_deferred_row_wrapping_an_instance_holds_it() {
    // Given, When
    let skip = page(true);

    // Then
    let (row, root) = (skip.rows[ROWS - 1], instance(&skip, ROWS - 1));
    assert_eq!(
        holder(&skip, root),
        Some(row),
        "the wrapping row holds it\n{FIX}"
    );
}

#[test]
fn an_unmarked_write_to_an_instance_a_deferred_row_wraps_is_refused_naming_the_row() {
    // Given
    let skip = page(true);
    let (row, root) = (skip.rows[ROWS - 1], instance(&skip, ROWS - 1));

    // When
    written_unmarked(&mut skip.doc.borrow_mut(), root);
    let message = panic_of(|| drop(skip.doc.borrow_mut().update(VIEWPORT).map(|_| ())));

    // Then
    let named = format!("deferred row {row:?} holds node-free instance {root:?} with other styles");
    assert!(message.contains(&named), "{message}\n{FIX}");
}

#[test]
fn a_deferred_row_decided_again_with_another_instance_holds_the_new_one_alone() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When
    let (old, new) = replaced(&mut full, &mut skip);

    // Then
    let row = skip.rows[ROWS - 1];
    assert_eq!(
        holder(&skip, new),
        Some(row),
        "the new instance held\n{FIX}"
    );
    assert_eq!(holder(&skip, old), None, "the old one is not\n{FIX}");
}

#[test]
fn an_unmarked_write_to_the_instance_a_row_took_again_is_refused_naming_the_row() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));
    let (_, new) = replaced(&mut full, &mut skip);
    let row = skip.rows[ROWS - 1];

    // When
    written_unmarked(&mut skip.doc.borrow_mut(), new);
    let message = panic_of(|| drop(skip.doc.borrow_mut().update(VIEWPORT).map(|_| ())));

    // Then
    let named = format!("deferred row {row:?} holds node-free instance {new:?} with other styles");
    assert!(message.contains(&named), "{message}\n{FIX}");
}
