//! A rebuild builds every row it puts in one boxes list, emptied and
//! filled again for each (`build_scratch.rs`).

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::boxes::{Source, build_into, lists_made};
use crate::layout::build_scratch::BuildScratch;
use crate::update::Viewport;

const VIEW: Viewport = Viewport {
    width: 200.0,
    height: 100.0,
    scale: 1.0,
};

/// A row under `list`: a div holding a cell div with text, and text of
/// its own.
fn row(doc: &mut Document, list: NodeId, label: &str) -> NodeId {
    let row = doc.create_element("div");
    let cell = doc.create_element("div");
    let text = doc.create_text(label);
    doc.append(cell, text);
    doc.append(row, cell);
    let own = doc.create_text("row");
    doc.append(row, own);
    doc.append(list, row);
    row
}

/// A list of `count` rows under body, updated once.
fn list(count: usize) -> (Document, NodeId) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let list = doc.create_element("div");
    doc.append(body, list);
    for index in 0..count {
        row(&mut doc, list, &format!("cell {index}"));
    }
    doc.update(VIEW).expect("updates");
    (doc, list)
}

/// How many lists of boxes, keys and slots the update makes that builds
/// `rows` rows put into a list of five, those of the debug build's checks
/// among them.
fn lists_made_putting(rows: usize) -> usize {
    let (mut doc, list) = list(5);
    for index in 0..rows {
        row(&mut doc, list, &format!("new {index}"));
    }
    let before = lists_made();
    doc.update(VIEW).expect("updates");
    lists_made() - before
}

#[test]
fn twenty_rows_put_in_one_update_are_built_in_one_list() {
    // When: twenty rows put in at once, and one
    let (twenty, one) = (lists_made_putting(20), lists_made_putting(1));

    // Then: the rebuild made its three lists once, however many rows; in
    // a debug build the checks of the boxes (`rebuild_check.rs`) and of
    // their layout (`layout_check.rs`) each make three for a fresh build
    let builds = if cfg!(debug_assertions) { 3 } else { 1 };
    assert_eq!((twenty, one), (3 * builds, 3 * builds));
}

#[test]
#[should_panic(expected = "still holding")]
fn a_build_into_a_list_that_still_holds_boxes_is_refused() {
    // Given: a list a build filled and no put drained
    let (doc, list) = list(2);
    let kept = doc.kept.as_ref().expect("updated");
    let source = Source {
        arena: &doc.arena,
        used: &kept.used,
        images: &doc.images,
        text_marks: None,
        regions_on: false,
        guard_built: crate::layout::region::nested::GuardBuilt::default(),
        rows: None,
    };
    let mut scratch = BuildScratch::new();
    build_into(&source, list, &mut scratch);

    // When: the next build is given it
    build_into(&source, list, &mut scratch);
}

#[test]
fn rows_put_in_one_update_report_each_box_built_once() {
    // Given: a list of five rows, laid out
    let (mut doc, list) = list(5);

    // When: three rows put in: each a row box, its cell, the cell's text
    // and the row's own text
    for index in 0..3 {
        row(&mut doc, list, &format!("new {index}"));
    }
    doc.update(VIEW).expect("updates");

    // Then: twelve boxes and the list's own, edited in place, are
    // reported built
    assert_eq!(doc.update_counts().boxes_built, 3 * 4 + 1);
}
