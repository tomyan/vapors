//! The walk from each mark to its region root (`region_marks.rs`) is
//! skipped while no region stands and no hinted element that could
//! stand was ever built (lead E675): then no mark has a root to find.
//! These tests hold when it is skipped, and that a root still stands at
//! its first admission after a style or structure change, a removal and
//! reinsertion, and edits of several kinds in one update, laid out and
//! painted as with regions off.

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use super::selection_tests::{CSS, FIX, hinted, standing, update};
use crate::document::Document;
use crate::layout::region::build::production_selection;
use crate::layout::region::parity::assert_as_off;

/// A page of one hinted root for each of `roots` (its class, its items'
/// class), each holding two items, with regions off and on, updated.
pub(super) fn pages(roots: &[(&str, &str)]) -> [(Document, Vec<NodeId>); 2] {
    [true, false].map(|regions_off| {
        let mut doc = Document::new(FontSystem::bundle_only());
        doc.boxes.regions_off = regions_off;
        let nodes = roots
            .iter()
            .map(|(class, item)| hinted(&mut doc, class, item, &["one", "two"]));
        let nodes = nodes.collect();
        doc.add_stylesheet("page.css", CSS).expect("parses");
        update(&mut doc);
        (doc, nodes)
    })
}

/// `change` made to both pages, each then updated.
pub(super) fn changed(
    pages: &mut [(Document, Vec<NodeId>); 2],
    change: impl Fn(&mut Document, &mut Vec<NodeId>),
) {
    for (doc, roots) in pages {
        change(doc, roots);
        update(doc);
    }
}

/// The first text of `root`'s first item set to `text`.
pub(super) fn retext(doc: &mut Document, root: NodeId, text: &str) {
    let item = doc.children(root)[0];
    let node = doc.children(item)[0];
    doc.set_text(node, text);
}

#[test]
fn a_page_whose_hinted_roots_cannot_be_rows_walks_from_no_mark() {
    // Given: a card of lines and a padded row; neither can be a row
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row padded", "label")]);

    // When: a text under each changes
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[0], "a line, changed");
        retext(doc, roots[1], "changed");
    });

    // Then
    let [(off, _), (on, _)] = &pages;
    assert_eq!(
        (on.boxes.region_mark_walks, on.boxes.region_candidates),
        (0, false),
        "{FIX}"
    );
    assert_as_off(off, on, FIX);
}

#[test]
fn a_page_with_a_root_that_could_be_a_row_walks_from_its_marks() {
    // Given: a row whose item is edged: its own style is a row's, the
    // guard refuses it, so no region stands
    let _production = production_selection();
    let mut pages = pages(&[("row", "label edged")]);
    assert_eq!(standing(&pages[1].0), [], "{FIX}");

    // When
    changed(&mut pages, |doc, roots| retext(doc, roots[0], "changed"));

    // Then
    let on = &pages[1].0;
    assert!(
        on.boxes.region_candidates && on.boxes.region_mark_walks >= 1,
        "{FIX}"
    );
}

#[test]
fn a_root_is_admitted_when_a_style_change_first_makes_it_a_row() {
    // Given: no candidate, no walk
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row padded", "label")]);

    // When: the padded row loses its padding
    changed(&mut pages, |doc, roots| {
        doc.set_attribute(roots[1], "class", "row");
    });

    // Then: it stands, at once, laid out by the row program this update
    // and not from its box's kept layout as a block
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_eq!(
        (on.boxes.region_mark_walks, on.boxes.region_counts.programs),
        (0, 1),
        "{FIX}"
    );
    assert_as_off(off, on, FIX);

    // When / Then: a text under it then changes
    changed(&mut pages, |doc, roots| retext(doc, roots[1], "changed"));
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn a_row_inserted_into_a_page_with_no_candidate_is_admitted() {
    // Given
    let _production = production_selection();
    let mut pages = pages(&[("card", "line")]);

    // When: a hinted row is added
    changed(&mut pages, |doc, roots| {
        roots.push(hinted(doc, "row", "label", &["new", "row"]));
    });

    // Then
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn a_row_removed_and_another_inserted_is_admitted_again() {
    // Given: a row standing
    let _production = production_selection();
    let mut pages = pages(&[("card", "line"), ("row", "label")]);
    assert_eq!(standing(&pages[1].0), [pages[1].1[1]], "{FIX}");

    // When / Then: removed, no region stands
    changed(&mut pages, |doc, roots| {
        let row = roots.pop().expect("the row");
        doc.remove(row);
    });
    assert_eq!(standing(&pages[1].0), [], "{FIX}");

    // When / Then: a row inserted, with an edit under the card
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[0], "a line, changed");
        roots.push(hinted(doc, "row", "label", &["back", "again"]));
    });
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(standing(on), [roots[1]], "{FIX}");
    assert_as_off(off, on, FIX);
}

#[test]
fn edits_of_several_kinds_in_one_update_admit_each_root_that_became_a_row() {
    // Given: a card, a padded row, and a row refused for its edged items
    let _production = production_selection();
    let mut pages = pages(&[
        ("card", "line"),
        ("row padded", "label"),
        ("row", "label edged"),
    ]);
    assert_eq!(standing(&pages[1].0), [], "{FIX}");

    // When, in one update: a text under the card changes, the padded
    // row loses its padding, and the edged items lose their borders (a
    // change under the root, which is not itself marked)
    changed(&mut pages, |doc, roots| {
        retext(doc, roots[0], "a line, changed");
        doc.set_attribute(roots[1], "class", "row");
        for item in doc.children(roots[2]) {
            doc.set_attribute(item, "class", "label");
        }
    });

    // Then
    let [(off, _), (on, roots)] = &pages;
    assert_eq!(standing(on), [roots[1], roots[2]], "{FIX}");
    assert_as_off(off, on, FIX);
}
