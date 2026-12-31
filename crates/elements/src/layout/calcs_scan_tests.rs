//! The kept calcs scan an element's style for calcs only when its
//! allocation holds one (`Counted::holds_calc`), and then keep each
//! element's calc.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::scanned;
use crate::document::Document;
use crate::test_rows::viewport;

/// A page of `count` elements of class `row` under the body, styled by
/// `css`, not yet updated.
fn page(css: &str, count: usize) -> (Document, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("rows.css", css).expect("parses");
    let body = doc.body();
    let rows = (0..count)
        .map(|_| {
            let row = doc.create_element("div");
            doc.set_attribute(row, "class", "row");
            doc.append(body, row);
            row
        })
        .collect();
    (doc, rows)
}

/// The styles scanned for calcs while `doc` updates.
fn scanned_in_update(doc: &mut Document) -> usize {
    let before = scanned();
    doc.update(viewport()).expect("updates");
    scanned() - before
}

#[test]
fn elements_whose_style_holds_no_calc_are_not_scanned_for_calcs() {
    // Given
    let (mut doc, _) = page(".row { width: 50%; height: 10px; }", 8);

    // When
    let scanned = scanned_in_update(&mut doc);

    // Then
    assert_eq!(scanned, 0);
}

#[test]
fn each_element_whose_style_holds_a_calc_keeps_its_calc() {
    // Given
    let (mut doc, rows) = page(".row { width: calc(50% + 10px); height: 10px; }", 8);

    // When
    let scanned = scanned_in_update(&mut doc);

    // Then
    assert_eq!(scanned, rows.len(), "each row's style is scanned once");
    let calcs = &doc.kept.as_ref().expect("updated").calcs;
    for row in rows {
        let handles = calcs.by_node.get(&row).expect("the row keeps its calcs");
        assert_eq!(handles.len(), 1, "{row:?} keeps one calc");
        // calc(50% + 10px) against a 100 px basis
        let px = calcs.resolve(std::ptr::without_provenance(handles[0].handle), 100.0);
        assert!((px - 60.0).abs() < 1e-3, "{row:?}'s calc resolves to {px}");
    }
    assert_eq!(calcs.failure(), None, "every row's calc is in the table");
}
