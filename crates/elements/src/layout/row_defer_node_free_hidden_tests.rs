//! Deferred node-free rows changed while their list has no box: under
//! a `display: none` ancestor, or in a subtree detached and kept. A
//! change marks the row's root, but the mark's owner sits above the
//! boxless ancestor (`owners.rs`), so no pass decides the row again
//! while it is hidden. Each page against the same page with every box
//! built, through the list shown or attached again.

use vapors_dom::Dom;

use super::super::{Page, both, scroll};
use super::{FIX, ROWS, pages};

/// Each page with `.none { display: none }` added and the scroller
/// given it; both updated.
fn hidden() -> (Page, Page) {
    let (mut full, mut skip) = pages();
    both(&mut full, &mut skip, "the scroller hidden", |page| {
        let mut doc = page.doc.borrow_mut();
        doc.add_stylesheet("hidden.css", ".none { display: none; }")
            .expect("parses");
        doc.set_attribute(page.scroller, "class", "scroller none");
    });
    (full, skip)
}

/// The scroller shown again on both pages, both updated and compared.
fn shown(full: &mut Page, skip: &mut Page) {
    both(full, skip, "the scroller shown again", |page| {
        let scroller = page.scroller;
        page.doc
            .borrow_mut()
            .set_attribute(scroller, "class", "scroller");
    });
}

/// Both pages scrolled partway, to the list's end and back, two updates a step,
/// and compared: the rows enter and leave the window by the list's
/// order (`row_defer_order.rs`), which must hold the rows decided afresh.
fn scrolled_through(full: &mut Page, skip: &mut Page) {
    for y in [1200.0, 4000.0, 0.0] {
        both(full, skip, &format!("scrolled to {y}"), |page| {
            scroll(page, y);
        });
        both(full, skip, "an update after it", |_| {});
    }
}

#[test]
fn deferred_node_free_rows_restyled_while_their_list_is_hidden_show_as_the_full_build() {
    // Given
    let (mut full, mut skip) = hidden();

    // When: each name's colour changes while hidden, then the list shows
    both(
        &mut full,
        &mut skip,
        "the list made hot while hidden",
        |page| {
            let list = page.list;
            page.doc
                .borrow_mut()
                .set_attribute(list, "class", "list hot");
        },
    );
    shown(&mut full, &mut skip);
    scrolled_through(&mut full, &mut skip);

    // Then: `both` found the pages the same, and nothing panicked
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS, "every row stays node-free\n{FIX}");
}

#[test]
fn deferred_node_free_rows_made_taller_while_their_list_is_hidden_are_placed_as_the_full_build() {
    // Given
    let (mut full, mut skip) = hidden();

    // When: each row and its name made taller while hidden, so each
    // instance's styles change, then the list shown and scrolled to its
    // far rows and back
    both(
        &mut full,
        &mut skip,
        "the rows made taller while hidden",
        |page| {
            let list = page.list;
            let mut doc = page.doc.borrow_mut();
            doc.add_stylesheet(
                "tall.css",
                ".tall .frow { height: 60px; } .tall .fname { height: 30px; }",
            )
            .expect("parses");
            doc.set_attribute(list, "class", "list tall");
        },
    );
    shown(&mut full, &mut skip);
    scrolled_through(&mut full, &mut skip);

    // Then: `both` found every row's placement and the scene the same at
    // each step, so no record of the old heights answered after the show
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS, "every row stays node-free\n{FIX}");
}

#[test]
fn a_deferred_node_free_rows_text_set_while_its_list_is_hidden_shows_as_the_full_build() {
    // Given
    let (mut full, mut skip) = hidden();

    // When: the last row's name text set while hidden, then the list shows
    both(&mut full, &mut skip, "a hidden row's text set", |page| {
        let mut doc = page.doc.borrow_mut();
        let name = doc.children(page.rows[ROWS - 1])[0];
        let text = doc.children(name)[0];
        doc.set_text(text, "changed");
    });
    shown(&mut full, &mut skip);
    scrolled_through(&mut full, &mut skip);

    // Then: `both` found the pages the same, and nothing panicked
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS - 1, "the changed row is ordinary\n{FIX}");
}

/// A guard, not a defect found: restyle skips subtrees that are not
/// attached (`restyle_pass.rs` `dirty_roots` filters on `attached`), so
/// no instance changes while detached; attaching again restyles and
/// marks the rows together.
#[test]
fn deferred_node_free_rows_restyled_while_their_list_is_detached_show_as_the_full_build() {
    // Given: each page's scroller moved into a div outside the document,
    // kept alive
    let (mut full, mut skip) = pages();
    both(&mut full, &mut skip, "the scroller detached", |page| {
        let mut doc = page.doc.borrow_mut();
        let holder = doc.create_element("div");
        doc.append(holder, page.scroller);
    });

    // When: each name's colour changes while detached, then the scroller
    // is attached again
    both(
        &mut full,
        &mut skip,
        "the list made hot while detached",
        |page| {
            let list = page.list;
            page.doc
                .borrow_mut()
                .set_attribute(list, "class", "list hot");
        },
    );
    both(
        &mut full,
        &mut skip,
        "the scroller attached again",
        |page| {
            let mut doc = page.doc.borrow_mut();
            let body = doc.body();
            doc.append(body, page.scroller);
        },
    );

    // Then: `both` found the pages the same, and nothing panicked
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS, "every row stays node-free\n{FIX}");
}

/// Runs `step` on both pages and updates them, comparing nothing: the
/// pages' rows are freed, and a reader of a freed node is refused.
fn each_updated(full: &mut Page, skip: &mut Page, step: impl Fn(&mut Page)) {
    for page in [full, skip] {
        step(page);
        page.doc
            .borrow_mut()
            .update(super::super::VIEWPORT)
            .expect("updates");
    }
}

#[test]
fn a_detached_deferred_node_free_rows_text_set_shows_as_the_full_build_once_attached() {
    // Given: each page's scroller moved into a div outside the document
    let (mut full, mut skip) = pages();
    each_updated(&mut full, &mut skip, |page| {
        let mut doc = page.doc.borrow_mut();
        let holder = doc.create_element("div");
        doc.append(holder, page.scroller);
    });

    // When: the last row's name text set while detached, then attached
    each_updated(&mut full, &mut skip, |page| {
        let mut doc = page.doc.borrow_mut();
        let name = doc.children(page.rows[ROWS - 1])[0];
        let text = doc.children(name)[0];
        doc.set_text(text, "changed");
    });
    both(
        &mut full,
        &mut skip,
        "the scroller attached again",
        |page| {
            let mut doc = page.doc.borrow_mut();
            let body = doc.body();
            doc.append(body, page.scroller);
        },
    );
    scrolled_through(&mut full, &mut skip);

    // Then: `both` found the pages the same, and nothing panicked
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS - 1, "the changed row is ordinary\n{FIX}");
}

#[test]
fn deferred_node_free_rows_removed_with_their_list_and_mounted_afresh_show_as_the_full_build() {
    // Given: each page's scroller removed, freeing its rows, as an `{if}`
    // whose branch goes away does (`vapors_dom::blocks::conditional`)
    let (mut full, mut skip) = pages();
    each_updated(&mut full, &mut skip, |page| {
        page.doc.borrow_mut().remove(page.scroller);
    });

    // When: a restyle while it is gone, then a new scroller and rows
    // mounted, as the branch coming back builds them afresh
    each_updated(&mut full, &mut skip, |page| {
        let body = page.doc.borrow().body();
        page.doc.borrow_mut().set_attribute(body, "class", "hot");
    });
    for page in [&mut full, &mut skip] {
        let mut doc = page.doc.borrow_mut();
        let body = doc.body();
        page.scroller = super::div(&mut doc, body, "scroller");
        page.list = super::div(&mut doc, page.scroller, "list hot");
        page.rows = (0..ROWS)
            .map(|index| {
                let root = doc.mount_instance(&super::TEMPLATE, super::record(index));
                doc.append(page.list, root);
                root
            })
            .collect();
    }
    both(&mut full, &mut skip, "the list mounted afresh", |_| {});

    // Then: `both` found the pages the same, and nothing panicked
    let roots = skip.doc.borrow().node_free_roots();
    assert_eq!(roots, ROWS, "every new row is node-free\n{FIX}");
}
