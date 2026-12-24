//! The update whose paint hides text trims the text cache's unheld text
//! to a quarter of the cap before it returns, so nothing allocated after
//! it comes before the trim, and the text the paint still shows is kept.
//! A page of 60 rows, with a cap scaled down to its text.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 2_000.0,
    scale: 1.0,
};

const ROWS: usize = 60;
/// Over the 60 rows' estimated unheld text once hidden (about 267 KB;
/// 40 rows hidden leave 177,840 bytes), and a quarter of it under 40
/// rows', so the trim to a quarter of the cap is one only this rule
/// makes: no cap trim runs, and each test fails without it.
const CAP: usize = 512 << 10;

/// The page with its rows shown and the cap at `CAP`; the rows.
fn page() -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet(
        "t.css",
        ".gone { display: none; } .row { font-size: 10px; }",
    )
    .expect("parses");
    let rows = (0..ROWS).map(|n| row(&mut doc, n)).collect();
    doc.update(VIEWPORT).expect("updates");
    doc.texts.set_cap(CAP);
    (doc, rows)
}

/// A row whose text is 60 bytes, unlike every other row's.
fn row(doc: &mut Document, n: usize) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "row");
    let text = doc.create_text(&format!("{n:>60}"));
    doc.append(row, text);
    let body = doc.body();
    doc.append(body, row);
    row
}

/// Hides `rows` and updates.
fn hide(doc: &mut Document, rows: &[NodeId]) {
    for &row in rows {
        doc.set_attribute(row, "class", "row gone");
    }
    doc.update(VIEWPORT).expect("updates");
}

#[test]
fn the_update_that_hides_every_row_returns_with_the_hidden_text_trimmed_to_a_quarter_of_the_cap() {
    // Given
    let (mut doc, rows) = page();

    // When
    hide(&mut doc, &rows);

    // Then
    let unheld = doc.texts.unheld_bytes();
    assert!(unheld <= CAP / 4, "{unheld} unheld after the hiding update");
}

#[test]
fn a_partial_shrink_trims_the_hidden_text_and_the_next_update_rebuilds_none_of_the_shown_rows() {
    // Given: 20 of the 60 rows left shown, under half
    let (mut doc, rows) = page();
    hide(&mut doc, &rows[20..]);
    let unheld = doc.texts.unheld_bytes();
    assert!(
        unheld <= CAP / 4,
        "{unheld} unheld: the partial shrink did not trim"
    );

    // When
    doc.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!((doc.text_layouts_built(), doc.texts_shaped()), (0, 0));
}
