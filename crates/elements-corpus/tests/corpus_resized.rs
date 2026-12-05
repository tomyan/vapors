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

/// The lane children asked by each change of viewport after the
/// first, on one document of `fixture`.
fn asked_at_each_change(name: &str) -> Vec<(String, usize)> {
    let fixture = all().into_iter().find(|f| f.name == name);
    let fixture = fixture.unwrap_or_else(|| panic!("{name} is a fixture"));
    let doc = mounted(&fixture);
    let viewports = chromium_boxes(fixture.name);
    boxes_at(&doc, fixture.name, viewports[0].0);
    let asked = |(viewport, _): &(_, Vec<_>)| {
        boxes_at(&doc, fixture.name, *viewport);
        let counts = doc.borrow().update_counts();
        (size(*viewport), counts.lane_children_asked)
    };
    viewports[1..].iter().map(asked).collect()
}

#[test]
fn the_resized_fixtures_are_laid_out_by_their_lanes_at_each_width() {
    // Given: the fixtures whose boxes hold what a lane keeps between
    // widths; a lane that declined would give the same boxes by Taffy
    for (name, wanted) in [("resized_list", LIST), ("resized_readers", READERS)] {
        // When
        let asked = asked_at_each_change(name);

        // Then
        for (at, asked) in asked {
            assert_eq!(asked, wanted, "{name} at {at}");
        }
    }
}

/// The asks of one width change of `resized_list`. The list's lane
/// asks each of its 4 rows once, for the column's first height query
/// of the list, answered aside; the second query is answered from the
/// first, and the list's layout takes the lane the query filled, since
/// no row reads the list's height. The column's lane asks each of its
/// 3 items once, for its own layout. A lane that declined as a whole
/// would ask none of its children.
const LIST: usize = 4 + 3;

/// The asks of one change of `resized_readers`. The list's lane asks
/// each of its 5 rows once for the first height query, and at the
/// layout, which knows the list's height, asks again the 3 that read
/// it: the two of percentage `min-height` and the one of percentage
/// `top`. The column's lane asks its head, then meets its growing list
/// and hands the column to Taffy (`FlexGrow`): 1 ask.
const READERS: usize = 5 + 3 + 1;
