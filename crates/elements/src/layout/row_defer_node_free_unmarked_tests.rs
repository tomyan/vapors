//! Deferred node-free rows restyled to the styles they had, by a
//! restyle that reaches them with no box mark on them or on the list:
//! a write beside an ancestor when a sheet has a sibling combinator
//! (`restyle.rs` `mark_changed`), and a hover flip on an ancestor that
//! a sheet names before the row roots (`mark_flag`). Each page against
//! the same page with every box built, over two updates: the second
//! begins with the check of the deferred rows' instances.

use vapors_dom::{Dom, NodeId};

use super::super::{Page, both};
use super::{FIX, ROWS, pages};
use crate::document::Document;

/// A `div` of no class appended to the body after the scroller, on each
/// page, with `sheet` added; both updated.
fn beside(full: &mut Page, skip: &mut Page, sheet: &str) {
    both(
        full,
        skip,
        "a sheet and a div beside the scroller added",
        |page| {
            let mut doc = page.doc.borrow_mut();
            doc.add_stylesheet("unmarked.css", sheet).expect("parses");
            let body = doc.body();
            let node = doc.create_element("div");
            doc.append(body, node);
        },
    );
}

/// The div [`beside`] added: the body's last child.
fn added(page: &Page) -> NodeId {
    let doc = page.doc.borrow();
    *doc.children(doc.body()).last().expect("the div added")
}

/// Writes `name` on the added div; `data-note` is read by no sheet.
fn written(page: &Page, name: &str, value: &str) {
    let div = added(page);
    page.doc.borrow_mut().set_attribute(div, name, value);
}

#[test]
fn a_class_written_beside_an_ancestor_of_deferred_node_free_rows_under_a_sibling_selector_shows_as_the_full_build()
 {
    // Given: a sheet with a sibling combinator, so a write on the div
    // restyles its parent's subtree, the rows included, to the styles
    // they had
    let (mut full, mut skip) = pages();
    beside(&mut full, &mut skip, ".a + .b { color: rgb(9 9 9); }");

    // When: the div's class written, then an update that is not quiet
    both(&mut full, &mut skip, "the div's class written", |page| {
        written(page, "class", "x");
    });
    both(&mut full, &mut skip, "an update after it", |page| {
        written(page, "data-note", "1");
    });

    // Then: `both` found the pages the same, and nothing panicked
    let rows = skip.doc.borrow().node_free_roots();
    assert_eq!(rows, ROWS, "every row stays node-free\n{FIX}");
}

#[test]
fn the_pointer_entering_an_ancestor_of_deferred_node_free_rows_under_a_hover_selector_on_their_roots_shows_as_the_full_build()
 {
    // Given: a sheet naming the scroller's hover before the row roots,
    // with the height a row has, so the flip restyles each root's subtree
    // to the styles it had. A rule reaching a template element instead
    // (`.scroller:hover .fname`) is refused at the update, as
    // `instance_state_tests.rs` pins for `.row:hover .cell`.
    let (mut full, mut skip) = pages();
    beside(
        &mut full,
        &mut skip,
        ".scroller:hover .frow { height: 40px; }",
    );

    // When: the pointer enters the scroller, then an update that is not
    // quiet
    both(
        &mut full,
        &mut skip,
        "the pointer over the scroller",
        |page| {
            Document::pointer_moved(&page.doc, [100.0, 100.0]);
        },
    );
    both(&mut full, &mut skip, "an update after it", |page| {
        written(page, "data-note", "1");
    });

    // Then: `both` found the pages the same, and nothing panicked
    let hovered = skip.doc.borrow().pointer.hovered;
    assert!(hovered.is_some(), "the pointer is over the page\n{FIX}");
}
