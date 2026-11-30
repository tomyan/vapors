//! What a scene transform costs the document (docs/plans/one-tree.md,
//! D1, bounds B1, B2 and B6): one sink call per changed node; no update
//! due unless the pointer is over the scene, and then one that tests
//! the hover and restyles, lays out and checks nothing, whatever HTML is
//! beside the scene; one walk of a removed subtree for every scene map,
//! and none on a page with no scene.

use crate::support;

use support::scene_hits_page::{OFF, OVER_A, Page, page};
use support::scene_transforms::at;
use support::{document, element};
use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;

/// The page with `rows` `div`s after the scene's surface, the pointer
/// resting at `point`.
fn resting(rows: usize, point: [f32; 2]) -> Page {
    let page = page(".row { height: 2px; }");
    add_rows(&mut page.doc.borrow_mut(), rows);
    Document::pointer_moved(&page.doc, point);
    page.update();
    page
}

/// A `div` under the body holding `rows` `div.row`s.
fn add_rows(doc: &mut Document, rows: usize) -> NodeId {
    let body = doc.body();
    let list = element(doc, body, "div", "list");
    for _ in 0..rows {
        element(doc, list, "div", "row");
    }
    list
}

#[test]
fn one_of_100_meshes_moved_with_the_pointer_away_is_one_write_and_no_update() {
    // Given: B1
    let page = resting(0, OFF);
    let meshes = page.watched_meshes(100);
    page.settle();

    // When
    page.set(meshes[40].0, at(2.0));

    // Then: its sink alone, and nothing for an update to do
    let calls: usize = meshes.iter().map(|(_, seen)| seen.borrow().len()).sum();
    assert_eq!((calls, meshes[40].1.borrow().len()), (1, 1));
    assert_eq!(page.writes(), 1);
    assert!(!page.doc.borrow_mut().take_changed());
}

/// The counts of the update after a mesh moves under a resting pointer,
/// with `rows` rows of HTML beside the scene: whether an update was
/// due, then hovers tested, elements restyled, boxes laid out, nodes
/// checked, scene items built and text layouts built.
fn moved_under_the_pointer(rows: usize) -> (bool, [usize; 6]) {
    let page = resting(rows, OVER_A);
    let _seen = page.watch_transform(page.b);
    page.settle();
    page.set(page.b, at(2.0));
    let due = page.doc.borrow_mut().take_changed();
    page.update();
    let doc = page.doc.borrow();
    let counts = doc.update_counts();
    let counted = [
        counts.hovers_tested,
        counts.elements_restyled,
        counts.boxes_laid_out,
        counts.nodes_checked,
        counts.scene_items_built,
        doc.text_layouts_built(),
    ];
    (due, counted)
}

#[test]
fn a_mesh_moved_under_the_pointer_tests_the_hover_and_nothing_else() {
    // B2: the same beside 100 rows and beside 1000
    for rows in [100, 1000] {
        assert_eq!(
            moved_under_the_pointer(rows),
            (true, [1, 0, 0, 0, 0, 0]),
            "{rows} rows"
        );
    }
}

#[test]
fn a_removed_subtree_is_walked_once_for_every_scene_map() {
    // Given: B6. A scene with an appearance sink, a hit source and a
    // transform sink, and 999 rows in a list beside it
    let page = page("");
    let _seen = page.watch_transform(page.a);
    let list = add_rows(&mut page.doc.borrow_mut(), 999);
    page.settle();
    page.doc.borrow_mut().take_scene_map_visits();

    // When
    page.doc.borrow_mut().remove(list);

    // Then: the list and its rows, once
    assert_eq!(page.doc.borrow_mut().take_scene_map_visits(), 1000);
}

#[test]
fn a_removed_subtree_is_not_walked_on_a_page_with_no_scene() {
    // Given
    let mut doc = document();
    let list = add_rows(&mut doc, 999);

    // When
    doc.remove(list);

    // Then
    assert_eq!(doc.take_scene_map_visits(), 0);
}
