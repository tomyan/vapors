//! Rows taken out of scrollers, end to end through a document: the
//! plan notes the thumbs (`order_splice_layers.rs` `freed_thumbs`) and
//! the splice puts them back (`kept_order_thumbs.rs`); the debug build
//! compares the spliced order with a fresh walk on every update
//! (`kept_order_check.rs`), so a thumb out of place panics there.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::splice_decline::SpliceDecline;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 1.0,
};
const CSS: &str = "body { margin: 0; } \
    .outer { height: 60px; overflow: auto; } \
    .inner { height: 100px; overflow: auto; } \
    .row { position: relative; height: 40px; }";

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// A document whose body holds `class`ed scrollers nested in that
/// order, the last holding `rows` positioned rows; updated. The rows.
fn page(nested: &[&str], rows: usize) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("t.css", CSS).expect("parses");
    let mut parent = doc.body();
    for class in nested {
        parent = child(&mut doc, parent, class);
    }
    let rows = (0..rows).map(|_| child(&mut doc, parent, "row")).collect();
    doc.update(VIEWPORT).expect("updates");
    (doc, rows)
}

/// The order walks, splices and decline after `rows` are taken out.
fn taken_out(doc: &mut Document, rows: &[NodeId]) -> (usize, usize, Option<SpliceDecline>) {
    for &row in rows {
        doc.remove(row);
    }
    doc.update(VIEWPORT).expect("updates");
    let counts = doc.update_counts();
    (
        counts.order_walks,
        counts.order_splices,
        counts.splice_decline,
    )
}

#[test]
fn the_last_row_of_a_scroller_inside_a_scroller_taken_out_puts_both_thumbs_back() {
    // Given: both thumbs follow the last row's box
    let (mut doc, rows) = page(&["outer", "inner"], 3);

    // When, Then: spliced, and the debug check holds it to a walk
    let counts = taken_out(&mut doc, &rows[2..]);
    assert_eq!(
        counts,
        (0, 1, None),
        "both thumbs put back (kept_order_thumbs.rs)"
    );
}

#[test]
fn every_row_of_a_scroller_taken_out_declines_for_the_thumb() {
    // Given
    let (mut doc, rows) = page(&["outer"], 2);

    // When
    let counts = taken_out(&mut doc, &rows);

    // Then: no box is left inside, so the thumb's place is not known
    assert_eq!(counts, (1, 0, Some(SpliceDecline::FreedBeforeThumb)));
}
