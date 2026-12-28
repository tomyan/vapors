//! Node-free rows deferred and then changed: a row removed, a member
//! named (made ordinary, R4), an accessibility consumer attached (R5),
//! and the input a member takes: a wheel, a hover and a press. Each page
//! against the same page with every box built.

use vapors_dom::Dom;

use vapors_dom::NodeId;

use super::super::{Page, VIEWPORT, both, deferred};
use super::{FIX, ROWS, page, pages};
use crate::document::Document;

#[test]
fn a_removed_deferred_rows_members_answer_nothing() {
    // Given: the last row, deferred
    let (mut full, mut skip) = pages();
    let last = ROWS - 1;
    let members = skip.doc.borrow().children(skip.rows[last]);

    // When
    both(&mut full, &mut skip, "the last row removed", |page| {
        let root = page.rows.pop().expect("a row");
        page.doc.borrow_mut().remove(root);
    });

    // Then: no paint keeps a box for an id freed with its root
    let doc = skip.doc.borrow();
    let painted = doc.painted().expect("updated");
    for member in members {
        assert_eq!(painted.border_box(member), None, "{member:?}\n{FIX}");
        assert!(!painted.is_visible(member), "{member:?}\n{FIX}");
    }
}

#[test]
fn a_deferred_rows_member_changed_makes_its_row_ordinary_and_answers_as_the_full_build() {
    // Given
    let (mut full, mut skip) = pages();
    let last = ROWS - 1;

    // When: a member named, so its instance is made ordinary (R4)
    both(
        &mut full,
        &mut skip,
        "a deferred member's attribute set",
        |page| {
            let mut doc = page.doc.borrow_mut();
            let name = doc.children(page.rows[last])[0];
            // not `class`, which its template sets and a write refuses
            doc.set_attribute(name, "data-note", "changed");
        },
    );

    // Then
    assert_eq!(
        skip.doc.borrow().node_free_roots(),
        ROWS - 1,
        "that row is ordinary\n{FIX}"
    );
    assert!(deferred(&skip) > ROWS / 2, "and rows still defer\n{FIX}");
}

#[test]
fn an_accessibility_consumer_attached_after_deferral_builds_every_row_from_nodes() {
    // Given
    let (mut full, mut skip) = pages();

    // When: R5 makes every instance ordinary; nothing defers while attached
    both(&mut full, &mut skip, "a consumer attached", |page| {
        // the taker has no drop: the consumer stays attached
        let _ = page
            .doc
            .borrow_mut()
            .ax_mirror_attach("row-defer-node-free")
            .expect("attaches");
    });

    // Then
    let doc = skip.doc.borrow();
    assert_eq!(doc.node_free_roots(), 0, "every row is ordinary\n{FIX}");
    assert_eq!(doc.deferred_rows(), 0, "and none is deferred\n{FIX}");
}

#[test]
fn an_accessibility_consumer_attached_to_a_node_free_page_with_every_box_built_keeps_its_paint() {
    // Given: no row deferred, to tell the attach's own paint from deferral's
    let full = page(true, false);

    // When: the update's kept-paint check compares with a new paint
    let _ = full
        .doc
        .borrow_mut()
        .ax_mirror_attach("node-free-full")
        .expect("attaches");
    full.doc.borrow_mut().update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(
        full.doc.borrow().node_free_roots(),
        0,
        "every row is ordinary\n{FIX}"
    );
}

/// The middle of row 1's name, a member of a built node-free row, and
/// the name, as `page` lays them out.
fn over_name(page: &Page) -> ([f32; 2], NodeId) {
    let doc = page.doc.borrow();
    let name = doc.children(page.rows[1])[0];
    let rect = doc
        .painted()
        .expect("updated")
        .border_box(name)
        .expect("row 1 is built");
    assert!(
        rect.width > 0.0 && rect.height > 0.0,
        "row 1's name has a box: {rect:?}"
    );
    (
        [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0],
        name,
    )
}

#[test]
fn a_wheel_over_a_node_free_member_scrolls_its_list() {
    // Given
    let (mut full, mut skip) = pages();

    let (point, name) = over_name(&skip);
    assert_eq!(over_name(&full).0, point, "the name's place\n{FIX}");
    // the same pointer over both, so their hovers agree
    Document::pointer_moved(&full.doc, point);
    Document::pointer_moved(&skip.doc, point);
    assert_eq!(
        skip.doc.borrow().pointer.hovered,
        Some(name),
        "the point is over the member\n{FIX}"
    );

    // When
    let moved = |page: &mut Page| page.doc.borrow_mut().scroll_by(point, [0.0, 120.0]);
    let (full_moved, skip_moved) = (moved(&mut full), moved(&mut skip));

    // Then: the scroller is the wheel's target, as for a row of nodes
    assert!(
        full_moved && skip_moved,
        "the wheel scrolled nothing: {full_moved} {skip_moved}\n{FIX}"
    );
    for page in [&full, &skip] {
        let offset = page.doc.borrow().scroll_offset(page.scroller);
        assert_eq!(offset, Some([0.0, 120.0]), "the list's offset\n{FIX}");
    }
    both(&mut full, &mut skip, "a wheel over a member", |_| {});
}

#[test]
fn a_pointer_over_a_node_free_member_hovers_it_and_a_press_there_answers_as_the_full_build() {
    // Given
    let (mut full, mut skip) = pages();
    let (point, name) = over_name(&skip);

    // When
    both(&mut full, &mut skip, "the pointer over a member", |page| {
        Document::pointer_moved(&page.doc, point);
    });
    both(&mut full, &mut skip, "a press and release there", |page| {
        Document::pointer_pressed(&page.doc, point);
        Document::pointer_released(&page.doc, point);
    });

    // Then: the hover is row 1's name, a member, in both
    for page in [&full, &skip] {
        assert_eq!(
            page.doc.borrow().pointer.hovered,
            Some(name),
            "the hovered member\n{FIX}"
        );
    }
}

#[test]
fn an_unchanged_restyle_of_deferred_node_free_rows_shows_what_the_full_build_shows_and_asks_them_again()
 {
    // Given
    let (mut full, mut skip) = pages();
    let deferred_before = deferred(&skip);
    let decided_before = skip.doc.borrow().rows_decided();
    let last = skip.rows[ROWS - 1];
    let name_style = |page: &Page| page.doc.borrow().instance_used_debug(last, 1);
    let style_before = name_style(&skip);
    assert!(
        style_before.is_some(),
        "the last row's name is styled, node-free"
    );

    // When: the list's class changes; each name restyles to the same style
    both(&mut full, &mut skip, "the list's class toggled", |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.list, "class", "list alt");
    });

    // Then: the same as the full build, the names' styles unchanged
    assert_eq!(
        name_style(&skip),
        style_before,
        "the restyle changed nothing\n{FIX}"
    );
    assert_eq!(
        deferred(&skip),
        deferred_before,
        "the same rows deferred\n{FIX}"
    );
    // the stale guard (`Rows::stale_instances`) builds each deferred row
    // whose instance's styles are new, though equal: each is asked again
    // (E788 pins this before any change to it)
    let decided = skip.doc.borrow().rows_decided() - decided_before;
    eprintln!("an unchanged restyle: {decided} rows decided again of {deferred_before} deferred");
    assert!(
        decided >= deferred_before,
        "the deferred rows asked again: {decided} of {deferred_before}\n{FIX}"
    );
}

#[test]
fn a_changed_member_style_of_deferred_node_free_rows_shows_as_the_full_build_once_they_are_built() {
    // Given
    let (mut full, mut skip) = pages();
    let deferred_before = deferred(&skip);
    let scene = |page: &Page| {
        format!(
            "{:?}",
            page.doc
                .borrow()
                .painted()
                .expect("updated")
                .scene()
                .to_scene()
        )
    };

    // When: each name's colour changes, nothing else of the rows; the
    // restyle marks each instance's root (`restyle_pass.rs`), which
    // `Rows::check_instances` holds it to
    both(&mut full, &mut skip, "the names' colour changed", |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.list, "class", "list hot");
    });

    // Then: rows defer still, and draw the new colour when built
    assert_eq!(
        deferred(&skip),
        deferred_before,
        "the same rows deferred\n{FIX}"
    );
    for y in [1000.0, 2000.0] {
        both(&mut full, &mut skip, &format!("scrolled to {y}"), |page| {
            super::super::scroll(page, y)
        });
        assert_eq!(scene(&full), scene(&skip), "the scene at {y}\n{FIX}");
    }
}
