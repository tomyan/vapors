//! A size change beside what else can happen to the kept styles
//! (docs/plans/resize-keeps-styles.md): an insert in the same update,
//! a restyle that failed at the new size, and another document
//! restyled between two updates on the same thread.

use crate::support;

use support::resize_page::{ALL, at, page};
use vapors_dom::Dom;

#[test]
fn an_element_inserted_in_the_update_that_resizes_is_styled_at_the_new_size() {
    // Given
    let page = page("", at(400.0, 300.0));

    // When: a row with a `vw` width goes in before the list's fourth,
    // and the window narrows, before one update
    let added = {
        let mut doc = page.doc.borrow_mut();
        let list = doc.parent(page.rows[3]).expect("the list");
        let added = doc.create_element("div");
        doc.set_attribute(added, "style", "width: 50vw; height: 10px");
        doc.insert_before(list, added, Some(page.rows[3]));
        added
    };
    let counts = page.update(at(300.0, 300.0));

    // Then: the styles were kept, and the row computed at 300
    assert_eq!(counts.elements_restyled, 1, "{counts:#?}");
    assert_eq!(page.rect(added)[2], 150.0);
    page.assert_fresh_at(at(300.0, 300.0), "narrower with a row more");
}

#[test]
fn a_resize_after_a_restyle_that_failed_at_another_size_starts_from_nothing() {
    // Given: a style that does not compute, met at a new size
    let page = page("", at(400.0, 300.0));
    page.set(page.note, "style", "width: var(--missing)");
    let failed = page.doc.borrow_mut().update(at(300.0, 300.0)).is_err();
    assert!(failed, "an unresolved var() refuses the update");

    // When: the style is mended and the window is another size again
    page.set(page.note, "style", "width: 50px");
    let counts = page.update(at(500.0, 300.0));

    // Then
    assert_eq!(counts.elements_restyled, ALL, "{counts:#?}");
    assert_eq!(page.rect(page.note)[2], 58.0);
    page.assert_fresh_at(at(500.0, 300.0), "mended");
}

#[test]
fn another_documents_viewport_read_is_not_this_documents() {
    // Given: this page reads no viewport; the other reads the width
    let plain = page("", at(400.0, 300.0));
    let reading = page(".cell { width: 20vw; }", at(400.0, 300.0));

    // When: the other restyles before each of this page's two size
    // changes. A read taken for this page's during the first would
    // make the second start from nothing.
    reading.update(at(500.0, 300.0));
    plain.update(at(450.0, 300.0));
    let read = reading.update(at(600.0, 300.0));
    let counts = plain.update(at(500.0, 300.0));

    // Then: this page keeps its styles; the other starts from nothing
    assert_eq!(counts.elements_restyled, 0, "{counts:#?}");
    assert_eq!(read.elements_restyled, ALL, "{read:#?}");
    assert_eq!(reading.rect(reading.cells[0])[2], 120.0);
    plain.assert_fresh_at(at(500.0, 300.0), "the plain page");
    reading.assert_fresh_at(at(600.0, 300.0), "the reading page");
}
