//! A viewport size change with no style that read the viewport keeps
//! every style and every box (docs/plans/resize-keeps-styles.md): the
//! update restyles and builds only what is marked, and its result is a
//! fresh update's at the new size.

use crate::support;

use support::resize_page::{ALL, Page, at, page};

const START: (f32, f32) = (400.0, 300.0);

fn started() -> Page {
    page("", at(START.0, START.1))
}

#[test]
fn the_first_update_restyles_and_builds_everything() {
    // Given, When: the counts the tests below compare against
    let counts = started().doc.borrow().update_counts();

    // Then
    assert_eq!(counts.elements_restyled, ALL);
    assert!(counts.boxes_built >= ALL, "{counts:#?}");
}

#[test]
fn a_size_change_restyles_no_element_and_builds_no_box() {
    let steps = [
        ("narrower", at(200.0, 300.0)),
        ("shorter", at(400.0, 150.0)),
        ("wider and taller", at(640.0, 480.0)),
    ];
    for (step, viewport) in steps {
        // Given
        let page = started();

        // When
        let counts = page.update(viewport);

        // Then
        assert_eq!(counts.elements_restyled, 0, "{step}: {counts:#?}");
        assert_eq!(counts.boxes_built, 0, "{step}: {counts:#?}");
        page.assert_fresh_at(viewport, step);
    }
}

#[test]
fn a_chain_of_size_changes_keeps_styles_at_every_step() {
    // Given
    let page = started();
    let sizes = [(200.0, 300.0), (200.0, 150.0), (640.0, 480.0), START];

    // When, Then: on the same document, so what an earlier size left
    // behind would show at a later one
    for (width, height) in sizes {
        let counts = page.update(at(width, height));
        assert_eq!(
            (counts.elements_restyled, counts.boxes_built),
            (0, 0),
            "at {width}x{height}: {counts:#?}"
        );
        assert_eq!(page.rect(page.rows[9]), [0.0, 180.0, width, 20.0]);
    }
    page.assert_fresh_at(at(START.0, START.1), "back at the start");
}

#[test]
fn the_note_wraps_onto_more_lines_in_a_narrower_window() {
    // Given
    let page = started();
    let wide = page.rect(page.note);

    // When
    page.update(at(200.0, 300.0));

    // Then: half the width, and taller for the lines it wrapped onto
    let narrow = page.rect(page.note);
    assert_eq!(narrow[2], 200.0);
    assert!(narrow[3] > wide[3], "{narrow:?} against {wide:?}");
    page.assert_fresh_at(at(200.0, 300.0), "narrower");
}

#[test]
fn a_class_change_with_a_size_change_restyles_that_subtree_only() {
    // Given
    let page = started();
    let row = page.rows[3];

    // When: the row and its cell are marked; the window narrows too
    page.set(row, "class", "row tall");
    let counts = page.update(at(200.0, 300.0));

    // Then
    assert_eq!(counts.elements_restyled, 2, "{counts:#?}");
    assert_eq!(page.rect(row), [0.0, 60.0, 200.0, 30.0]);
    assert_eq!(page.rect(page.rows[4])[1], 90.0);
    page.assert_fresh_at(at(200.0, 300.0), "narrower with a taller row");
}

#[test]
fn a_rule_under_a_media_condition_no_element_is_tested_against_keeps_styles() {
    // Given: no element has class `wide`, so the condition is never
    // evaluated and no style read the viewport
    let css = "@media (min-width: 500px) { .wide { color: red; } }";
    let page = page(css, at(START.0, START.1));

    // When: across the condition's width
    let counts = page.update(at(600.0, 300.0));

    // Then
    assert_eq!(counts.elements_restyled, 0, "{counts:#?}");
    page.assert_fresh_at(at(600.0, 300.0), "wider");
}
