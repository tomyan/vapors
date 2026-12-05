//! One document taken through a fixture's viewports, in order and then
//! back, against Chromium's boxes at each: what layout keeps from one
//! viewport (styles, boxes, a box's answers to what it was asked) must
//! give Chromium's layout at the next. `corpus.rs` holds a document
//! first shown at each viewport to the same boxes.

#[path = "corpus_support/boxes.rs"]
mod boxes;
#[path = "corpus_support/images.rs"]
mod images;
#[path = "corpus_support/scroll.rs"]
mod scroll;

use boxes::{boxes_at, chromium_boxes, differences, mounted, size, tolerance};
use vapors_elements_corpus::oracle::another_page;
use vapors_elements_corpus::{Fixture, all};

/// Where `fixture`, taken through its viewports and back on one
/// document, differs from Chromium's boxes; none for a fixture of one
/// viewport, which has nothing to keep.
fn resized_differences(fixture: &Fixture) -> Vec<String> {
    let theirs = chromium_boxes(fixture.name);
    let doc = mounted(fixture);
    let back = theirs.iter().rev().skip(1);
    let mut failures = Vec::new();
    for (viewport, boxes) in theirs.iter().chain(back) {
        let ours = boxes_at(&doc, fixture.name, *viewport);
        let found = differences(&ours, boxes, tolerance(fixture.style));
        if !found.is_empty() {
            let at = size(*viewport);
            let found = found.join("\n  ");
            failures.push(format!("{} resized to {at}:\n  {found}", fixture.name));
        }
    }
    failures
}

/// The fixtures laid out at more than one viewport, on a page of their own.
fn resizable() -> Vec<Fixture> {
    let on_its_page = |fixture: &Fixture| {
        another_page(fixture.name)
            .expect("its script parses")
            .is_none()
    };
    let several = |fixture: &Fixture| chromium_boxes(fixture.name).len() > 1;
    all()
        .into_iter()
        .filter(|fixture| on_its_page(fixture) && several(fixture))
        .collect()
}

#[test]
fn a_fixture_resized_through_its_viewports_lays_out_as_chromium_does() {
    // Given
    let fixtures = resizable();
    assert!(
        fixtures.iter().any(|f| f.name == "resized_list"),
        "resized_list is not among the fixtures of several viewports: the resized corpus \
         does not cover a list in a column; give it a `/* viewport */` comment of several sizes"
    );

    // When
    let failures: Vec<String> = fixtures.iter().flat_map(resized_differences).collect();

    // Then
    assert!(
        failures.is_empty(),
        "layout after a resize differs from Chromium's:\n{}",
        failures.join("\n")
    );
}

#[test]
fn resized_list_is_laid_out_by_its_lanes_at_each_width() {
    // Given: the fixture whose boxes hold what a lane keeps between
    // widths; a lane that declined would give the same boxes by Taffy
    let fixture = all().into_iter().find(|f| f.name == "resized_list");
    let fixture = fixture.expect("resized_list is a fixture");
    let doc = mounted(&fixture);
    let widths = chromium_boxes(fixture.name);
    boxes_at(&doc, fixture.name, widths[0].0);

    for (viewport, _) in &widths[1..] {
        // When
        boxes_at(&doc, fixture.name, *viewport);
        let counts = doc.borrow().update_counts();

        // Then
        let at = size(*viewport);
        assert_eq!(counts.lane_children_asked, ASKED, "at {at}: {counts:#?}");
    }
}

/// The asks of one width change of `resized_list`. The list's lane
/// asks each of its 4 rows once, for the column's first height query
/// of the list, answered aside; the second query is answered from the
/// first, and the list's layout takes the lane the query filled, since
/// no row reads the list's height. The column's lane asks each of its
/// 3 items once, for its own layout. A lane that declined as a whole
/// would ask none of its children.
const ASKED: usize = 4 + 3;
