//! A keyed block's removed rows run their cleanups during the edit that
//! removes them, once each, while their row is still placed, and before
//! any update; the rows that stay keep their nodes. The removed rows go
//! in the block's own order (a hash map's), so no order among them is
//! held here.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::blocks::keyed;
use vapors_dom::{Dom, NodeId, Root};
use vapors_signals::{Owner, Signal, on_cleanup};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::test_rows::viewport;

type Log = Rc<RefCell<Vec<(usize, bool)>>>;

/// A list of keyed rows, one per key of `keys`, each logging its key at
/// cleanup and whether its row was then still under the list; the
/// document, the block's owner, the list and each key's row.
fn keyed_rows(keys: Signal<Vec<usize>>, log: &Log) -> (Rc<RefCell<Document>>, Owner, Vec<NodeId>) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let list = {
        let mut d = doc.borrow_mut();
        d.add_stylesheet("rows", ".r + .r { color: rgb(1 2 3); }")
            .expect("parses");
        let list = d.create_element("div");
        let body = d.body();
        d.append(body, list);
        let anchor = d.create_text("");
        d.append(list, anchor);
        list
    };
    let anchor = doc.borrow().children(list)[0];
    let (log, owner) = (Rc::clone(log), Owner::new());
    let items = move || keys.get().into_iter().map(|key| (key, key)).collect();
    let row = move |dom: &Rc<RefCell<Document>>, parent, before, _, item: Signal<usize>| {
        let key = item.get_untracked();
        let node = dom.borrow_mut().create_element("div");
        dom.borrow_mut().set_attribute(node, "class", "r");
        dom.borrow_mut().insert_before(parent, node, before);
        let (dom, log) = (Rc::clone(dom), Rc::clone(&log));
        on_cleanup(move || {
            log.borrow_mut()
                .push((key, dom.borrow().parent(node) == Some(parent)));
        });
        vec![Root::Node(node)]
    };
    owner.with(|| keyed(&doc, list, anchor, "rows.wisp:1:1", items, row));
    doc.borrow_mut().update(viewport()).expect("mounts");
    let rows = crate::check::elements(&doc.borrow().arena, list)
        .into_iter()
        .skip(1)
        .collect();
    (doc, owner, rows)
}

#[test]
fn removed_keyed_rows_run_their_cleanups_once_each_while_placed_before_the_update() {
    // Given
    let keys = Signal::new((0..6).collect::<Vec<_>>());
    let log: Log = Rc::default();
    let (doc, _owner, rows) = keyed_rows(keys, &log);

    // When: two disjoint runs go
    keys.set(vec![2, 5]);

    // Then: before any update, each removed row cleaned up once while placed
    let mut cleaned = log.borrow().clone();
    cleaned.sort_unstable();
    let expected: Vec<(usize, bool)> = [0, 1, 3, 4].into_iter().map(|key| (key, true)).collect();
    assert_eq!(
        cleaned, expected,
        "cleanups by key, each with its row placed"
    );
    let staying = crate::check::elements(
        &doc.borrow().arena,
        doc.borrow().children(doc.borrow().body())[0],
    );
    assert_eq!(
        &staying[1..],
        &[rows[2], rows[5]],
        "the rows that stay keep their nodes"
    );
    doc.borrow_mut().update(viewport()).expect("updates");
    assert_eq!(log.borrow().len(), 4, "no cleanup runs again at the update");
}
