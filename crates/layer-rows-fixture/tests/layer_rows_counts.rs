//! The fixture's badges put in under every row, then taken out, each in
//! one update: spliced into and out of the kept paint order, the rows'
//! kept parts not visited (entry 321). Before every row's tag they go
//! before it; after it, as each row's last child, they go after the tag,
//! the layer before them (`order_splice_previous.rs`). With the splice of
//! positioned boxes disabled each update walks paint order instead, and
//! these fail.

use std::{any::Any, cell::RefCell, rc::Rc};

use vapors_dom::NodeId;
use vapors_elements::{Document, SpliceDecline, Viewport};
use vapors_layer_rows_fixture::layer_rows::{LayerRows, LayerRowsProps};
use vapors_layer_rows_fixture::layer_rows_after::{LayerRowsAfter, LayerRowsAfterProps};
use vapors_signals::Signal;
use vapors_text::FontSystem;

const VIEWPORT: Viewport = Viewport {
    width: 160.,
    height: 160.,
    scale: 1.,
};

/// Mounts one of the fixture's pages under `body` with its `marked`
/// signal, returning the mounted component.
type Mount = fn(&Rc<RefCell<Document>>, NodeId, Signal<bool>) -> Box<dyn Any>;

const BEFORE_TAG: Mount =
    |doc, body, marked| Box::new(LayerRows::mount(doc, body, LayerRowsProps { marked }));
const AFTER_TAG: Mount = |doc, body, marked| {
    Box::new(LayerRowsAfter::mount(
        doc,
        body,
        LayerRowsAfterProps { marked },
    ))
};

/// The page mounted and updated once, its `marked` signal, and the
/// mounted component, which the caller keeps for the test's length.
fn page(mount: Mount) -> (Rc<RefCell<Document>>, Signal<bool>, Box<dyn Any>) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let marked = Signal::new(false);
    let rows = mount(&doc, body, marked);
    doc.borrow_mut()
        .update(VIEWPORT)
        .expect("the page lays out");
    (doc, marked, rows)
}

/// (order walks, order splices, splice decline, kept parts visited) of
/// an update of `doc`.
fn updated(doc: &RefCell<Document>) -> (usize, usize, Option<SpliceDecline>, usize) {
    let mut doc = doc.borrow_mut();
    doc.update(VIEWPORT).expect("the page lays out");
    let counts = doc.update_counts();
    (
        counts.order_walks,
        counts.order_splices,
        counts.splice_decline,
        counts.parts_visited_kept,
    )
}

/// The counts of the updates marking the page on, off and on again.
fn toggled(mount: Mount) -> Vec<(usize, usize, Option<SpliceDecline>, usize)> {
    let (doc, marked, _rows) = page(mount);
    [true, false, true]
        .into_iter()
        .map(|on| {
            marked.set(on);
            updated(&doc)
        })
        .collect()
}

#[test]
fn badges_put_in_and_taken_out_under_every_row_are_spliced() {
    // Given, When: before every row's tag, on, off, on
    let seen = toggled(BEFORE_TAG);

    // Then
    assert_eq!(seen, vec![(0, 1, None, 0); 3]);
}

#[test]
fn badges_put_in_after_every_row_s_tag_and_taken_out_are_spliced() {
    // Given, When: after every row's tag, the rows' last children; on, off, on
    let seen = toggled(AFTER_TAG);

    // Then
    assert_eq!(seen, vec![(0, 1, None, 0); 3]);
}
