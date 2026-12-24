//! The paint's regions released before layout (E600-S6c): with 3,000
//! regions standing, a one-row edit lays one region out again and copies
//! none of the kept regions; and a member read from a paint whose
//! regions are taken panics, naming the fix, instead of answering.

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::element;
use crate::update::Viewport;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "update.rs releases the last paint's regions before layout (Painted::release_regions); reproduce: \
    cargo nextest run -p vapors-elements layout::region::snapshot_taken";

const VIEWPORT: Viewport = Viewport {
    width: 300.0,
    height: 200.0,
    scale: 1.0,
};

/// `rows` rows `div.row > div.text > div.line "n"`, regions `on`, each
/// text block hinted: the document and each row's line.
fn rows(rows: usize, on: bool) -> (Document, Vec<DomNode>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let lines = (0..rows)
        .map(|n| {
            let row = element(&mut doc, body, "row", None);
            let text = element(&mut doc, row, "text", None);
            doc.arena
                .get_mut(text, "hint")
                .element_mut()
                .expect("an element")
                .region_hint = true;
            element(&mut doc, text, "line", Some(&n.to_string()))
        })
        .collect();
    doc.add_stylesheet(
        "page.css",
        "body { margin: 0 } .line { height: 10px } .tall { height: 20px }",
    )
    .expect("parses");
    doc.boxes.regions_off = !on;
    doc.update(VIEWPORT).expect("updates");
    (doc, lines)
}

#[test]
fn a_one_row_edit_among_3000_regions_copies_none() {
    // Given
    let (mut doc, lines) = rows(3000, true);
    assert_eq!(doc.boxes.regions.records().count(), 3000, "{FIX}");

    // When
    doc.set_attribute(lines[1500], "class", "line tall");
    doc.update(VIEWPORT).expect("updates");

    // Then
    let counts = &doc.boxes.region_counts;
    assert_eq!(counts.evaluations, 1, "one region laid out again; {FIX}");
    assert_eq!(counts.snapshot_clones, 0, "{FIX}");
}

#[test]
#[should_panic(expected = "regions are taken")]
fn a_member_read_while_the_regions_are_taken_panics() {
    // Given
    let (mut doc, lines) = rows(1, true);
    let mut painted = doc.painted.take().expect("painted");

    // When
    painted.release_regions();
    let _ = painted.border_box(lines[0]);
}
