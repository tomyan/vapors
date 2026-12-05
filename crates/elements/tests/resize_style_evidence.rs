//! What a document knows about its styles' viewport reads holds across
//! incremental restyles (docs/plans/resize-keeps-styles.md, section 4):
//! a read made by any restyle since the last fresh one makes the next
//! size change fresh, whether the condition read held or not, and
//! whichever elements the restyles in between touched.

use crate::support;

use support::resize_page::{Page, at, page};
use support::{element, text};
use vapors_dom::Dom;

const RED: &str = "rgb(255 0 0)";
const WIDE: &str = "@media (min-width: 500px) { .wide { color: red; } }";

/// The page under [`WIDE`] at 400 px, where no element has `wide`.
fn below() -> Page {
    page(WIDE, at(400.0, 300.0))
}

fn is_red(page: &Page) -> bool {
    page.color(page.note) == RED
}

#[test]
fn an_element_that_gains_a_match_under_a_false_condition_follows_the_next_resize() {
    // Given: one size change that kept the styles
    let page = below();
    page.update(at(450.0, 300.0));

    // When: the note is tested against the rule, whose condition fails
    page.set(page.note, "class", "note wide");
    let gained = page.update(at(450.0, 300.0));
    assert_eq!(gained.elements_restyled, 1, "{gained:#?}");
    assert!(!is_red(&page));
    page.update(at(600.0, 300.0));

    // Then: the false condition was a read
    assert!(is_red(&page));
    page.assert_fresh_at(at(600.0, 300.0), "wider");
}

#[test]
fn an_element_that_gains_a_match_under_a_true_condition_follows_the_next_resize() {
    // Given
    let page = page(WIDE, at(600.0, 300.0));
    page.set(page.note, "class", "note wide");
    page.update(at(600.0, 300.0));
    assert!(is_red(&page));

    // When
    page.update(at(400.0, 300.0));

    // Then
    assert!(!is_red(&page));
    page.assert_fresh_at(at(400.0, 300.0), "narrower");
}

#[test]
fn a_gain_and_a_resize_in_one_update_use_the_new_size() {
    // Given
    let page = below();

    // When: the class and the width change before the same update
    page.set(page.note, "class", "note wide");
    page.update(at(600.0, 300.0));

    // Then
    assert!(is_red(&page));
    page.assert_fresh_at(at(600.0, 300.0), "wider with the class");
}

#[test]
fn a_read_is_remembered_through_restyles_that_read_nothing() {
    // Given: the note's style read the width at the first update
    let page = below();
    page.set(page.note, "class", "note wide");
    page.update(at(400.0, 300.0));

    // When: two restyles of other elements, which read no viewport
    page.set(page.rows[2], "class", "row tall");
    page.update(at(400.0, 300.0));
    page.set(page.rows[2], "class", "row");
    page.update(at(400.0, 300.0));
    page.update(at(600.0, 300.0));

    // Then
    assert!(is_red(&page));
    page.assert_fresh_at(at(600.0, 300.0), "wider");
}

#[test]
fn an_element_that_loses_its_match_is_as_fresh_after_later_resizes() {
    // Given: red at 600
    let page = page(WIDE, at(600.0, 300.0));
    page.set(page.note, "class", "note wide");
    page.update(at(600.0, 300.0));

    // When: the class goes; then narrower and wider. How much these
    // restyle is not pinned: remembering the read is the safe answer.
    page.set(page.note, "class", "note");
    page.update(at(600.0, 300.0));
    assert!(!is_red(&page));
    for width in [400.0, 700.0] {
        page.update(at(width, 300.0));
        assert!(!is_red(&page), "at {width}");
    }

    // Then
    page.assert_fresh_at(at(700.0, 300.0), "wider");
}

#[test]
fn a_match_lost_and_gained_again_follows_the_width() {
    // Given
    let page = below();
    for class in ["note wide", "note", "note wide"] {
        page.set(page.note, "class", class);
        page.update(at(400.0, 300.0));
    }

    // When
    page.update(at(600.0, 300.0));

    // Then
    assert!(is_red(&page));
    page.update(at(400.0, 300.0));
    assert!(!is_red(&page));
    page.assert_fresh_at(at(400.0, 300.0), "narrower again");
}

#[test]
fn a_style_attribute_that_gains_a_vh_length_follows_the_height() {
    // Given: a kept size change, then the attribute
    let page = page("", at(400.0, 300.0));
    page.update(at(400.0, 200.0));
    page.set(page.note, "style", "height: 10vh; padding: 0");
    page.update(at(400.0, 200.0));
    assert_eq!(page.rect(page.note)[3], 20.0);

    // When
    page.update(at(400.0, 500.0));

    // Then
    assert_eq!(page.rect(page.note)[3], 50.0);
    page.assert_fresh_at(at(400.0, 500.0), "taller");
}

#[test]
fn a_style_attribute_that_loses_its_vh_length_keeps_its_px_height() {
    // Given
    let page = page("", at(400.0, 300.0));
    page.set(page.note, "style", "height: 10vh; padding: 0");
    page.update(at(400.0, 300.0));

    // When
    page.set(page.note, "style", "height: 12px; padding: 0");
    page.update(at(400.0, 300.0));
    page.update(at(400.0, 500.0));

    // Then
    assert_eq!(page.rect(page.note)[3], 12.0);
    page.assert_fresh_at(at(400.0, 500.0), "taller");
}

#[test]
fn a_custom_property_set_to_a_vw_length_later_follows_the_width() {
    // Given: the cells use a property body does not set to `vw` yet
    let css = "body { --cell: 30px; } .cell { width: var(--cell); }";
    let page = page(css, at(400.0, 300.0));
    page.update(at(500.0, 300.0));

    // When: body's attribute sets it; the cells inherit it
    page.set(page.body, "style", "--cell: 10vw");
    page.update(at(500.0, 300.0));
    assert_eq!(page.rect(page.cells[4])[2], 50.0);
    page.update(at(300.0, 300.0));

    // Then
    assert_eq!(page.rect(page.cells[4])[2], 30.0);
    page.assert_fresh_at(at(300.0, 300.0), "narrower");
}

#[test]
fn an_element_added_with_a_vw_width_follows_the_width() {
    // Given: a kept size change, then a new element
    let page = page("", at(400.0, 300.0));
    page.update(at(500.0, 300.0));
    let added = {
        let mut doc = page.doc.borrow_mut();
        let added = element(&mut doc, page.body, "div", "added");
        doc.set_attribute(added, "style", "width: 50vw; height: 10px");
        text(&mut doc, added, "added");
        added
    };
    page.update(at(500.0, 300.0));
    assert_eq!(page.rect(added)[2], 250.0);

    // When
    page.update(at(300.0, 300.0));

    // Then
    assert_eq!(page.rect(added)[2], 150.0);
    page.assert_fresh_at(at(300.0, 300.0), "narrower");
}
