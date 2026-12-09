//! The fixture's badges put in before every row's tag, then taken out,
//! each in one update: spliced into and out of the kept paint order, the
//! rows' kept parts not visited (entry 321). With the splice of positioned
//! boxes disabled each update walks paint order instead, and this fails.

use std::{cell::RefCell, rc::Rc};

use vapors_elements::{Document, SpliceDecline, Viewport};
use vapors_layer_rows_fixture::layer_rows::{LayerRows, LayerRowsProps};
use vapors_signals::Signal;
use vapors_text::FontSystem;

const VIEWPORT: Viewport = Viewport {
    width: 160.,
    height: 160.,
    scale: 1.,
};

/// The page mounted and updated once, its `marked` signal, and the
/// mounted component, which the caller keeps for the test's length.
fn page() -> (Rc<RefCell<Document>>, Signal<bool>, LayerRows) {
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let marked = Signal::new(false);
    let rows = LayerRows::mount(&doc, body, LayerRowsProps { marked });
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

#[test]
fn badges_put_in_and_taken_out_under_every_row_are_spliced() {
    // Given
    let (doc, marked, _rows) = page();
    let mut seen = Vec::new();

    // When: on, off, on
    for on in [true, false, true] {
        marked.set(on);
        seen.push(updated(&doc));
    }

    // Then
    assert_eq!(seen, vec![(0, 1, None, 0); 3]);
}
