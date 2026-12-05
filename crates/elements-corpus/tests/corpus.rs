//! vapors-elements' layout of each fixture against Chromium's boxes in
//! `fixtures/<name>.boxes.json`. Every element's border box must be
//! within Chromium's layout unit (1/64 px), or within the tolerance a
//! fixture with text states in a `/* tolerance N */` comment, with why.

#[path = "corpus_support/boxes.rs"]
mod boxes;
#[path = "corpus_support/images.rs"]
mod images;
#[path = "corpus_support/scroll.rs"]
mod scroll;

use boxes::{boxes_at, chromium_boxes, differences, mounted, size, tolerance};
use vapors_elements_corpus::all;
use vapors_elements_corpus::oracle::{another_page, fixture_names};

#[test]
fn every_fixture_lays_out_as_chromium_does() {
    // Given
    let fixtures = all();
    assert!(
        !fixtures.is_empty(),
        "no layout fixtures: the corpus checks nothing"
    );
    let mut failures = Vec::new();
    for fixture in fixtures {
        // a fixture compared on another page by its script has no boxes
        if another_page(fixture.name)
            .expect("its script parses")
            .is_some()
        {
            continue;
        }
        for (viewport, theirs) in chromium_boxes(fixture.name) {
            // When
            let ours = boxes_at(&mounted(&fixture), fixture.name, viewport);

            // Then
            let found = differences(&ours, &theirs, tolerance(fixture.style));
            if !found.is_empty() {
                failures.push(format!(
                    "{} at {}:\n  {}",
                    fixture.name,
                    size(viewport),
                    found.join("\n  ")
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "layout differs from Chromium's:\n{}",
        failures.join("\n")
    );
}

#[test]
fn every_fixture_file_is_listed() {
    // Given
    let files = fixture_names().expect("fixtures dir");

    // When
    let listed: Vec<String> = all().iter().map(|f| f.name.to_owned()).collect();

    // Then
    assert_eq!(
        listed, files,
        "list each fixtures/*.wisp in src/lib.rs's fixtures![], sorted"
    );
}
