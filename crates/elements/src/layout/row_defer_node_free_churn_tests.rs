//! Node-free rows in a clipped list inside each row of an outer list:
//! the inner rows off their list's window defer, and when an outer row
//! leaves the screen and defers it forgets them (`row_defer_moves.rs`
//! `forget_under`). A row forgotten so is no longer checked on each pass
//! (`check_instances`).

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{CompiledSheet, Dom, NodeId};
use vapors_text::FontSystem;

use super::super::{Page, VIEWPORT, both, scroll};
use super::{FIX, KEYED, SCOPE, TEMPLATE, div, record};
use crate::document::Document;

const OUTER: usize = 12;
const INNER: usize = 10;
/// An outer row 200px tall holds a list clipped to 80px: 2 of its 40px
/// node-free rows show, the rest defer while the outer row is built.
const CSS: &str = ".scroller { height: 220px; overflow-y: auto; } .list { overflow: hidden; } \
    .orow { position: relative; height: 200px; } \
    .iscroll { position: absolute; top: 0; left: 0; width: 300px; height: 80px; overflow: hidden; }";

/// The outer list of [`OUTER`] rows, each holding [`INNER`] node-free
/// rows, with every box built or rows deferred; updated once.
fn page(defer: bool) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.set_node_free_proof(true);
    doc.add_style(CompiledSheet::for_tests(SCOPE, KEYED));
    let body = doc.body();
    let scroller = div(&mut doc, body, "scroller");
    let list = div(&mut doc, scroller, "list");
    let rows: Vec<NodeId> = (0..OUTER)
        .map(|outer| {
            let row = div(&mut doc, list, "orow");
            let inner = div(&mut doc, row, "iscroll");
            for at in 0..INNER {
                let root = doc.mount_instance(&TEMPLATE, record(outer * INNER + at));
                doc.append(inner, root);
            }
            row
        })
        .collect();
    doc.add_stylesheet("churn.css", CSS).expect("parses");
    doc.defer_rows(defer);
    doc.update(VIEWPORT).expect("updates");
    Page {
        doc: Rc::new(RefCell::new(doc)),
        scroller,
        list,
        rows,
    }
}

#[test]
fn inner_node_free_rows_forgotten_when_their_outer_row_defers_are_not_kept_as_checked() {
    // Given
    let (mut full, mut skip) = (page(false), page(true));

    // When: the outer list scrolled through, each outer row built as it
    // shows and deferred as it leaves, two updates a step
    for step in 1..OUTER {
        let y = 200.0 * f32::from(u8::try_from(step).expect("a small list"));
        both(&mut full, &mut skip, &format!("scrolled to {y}"), |page| {
            scroll(page, y)
        });
        both(&mut full, &mut skip, "an update after it", |_| {});
    }

    // Then: every row noted as holding instances is a deferred row
    let doc = skip.doc.borrow();
    assert!(doc.deferred_rows() > 0, "rows defer\n{FIX}");
    assert_eq!(
        doc.instanced_not_deferred(),
        0,
        "rows forgotten as deferred stay noted, checked each pass and never dropped\n{FIX}"
    );
}
