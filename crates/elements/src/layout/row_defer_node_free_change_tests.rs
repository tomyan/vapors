//! Node-free rows deferred and then changed: a row removed, a member
//! named (made ordinary, R4), a restyle that changes nothing and one
//! that changes a member's colour, and an instance changed with no mark,
//! which is refused. Each page against the same page with every box
//! built.

use vapors_dom::Dom;

use super::super::{Page, VIEWPORT, both, deferred};
use super::{FIX, ROWS, pages};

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
    // the list's class write marks the list (`dom_write.rs`), so its
    // subtree is built again and each deferred row is asked again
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
    let scene = |page: &Page| super::screen::on_screen(&page.doc.borrow());

    // When: each name's colour changes, nothing else of the rows; the
    // restyle marks each instance's root (`restyle_pass.rs`), which
    // the check after each pass (`row_defer_written.rs`) holds it to
    both(&mut full, &mut skip, "the names' colour changed", |page| {
        page.doc
            .borrow_mut()
            .set_attribute(page.list, "class", "list hot");
    });

    // Then: rows defer still, and draw the new colour when built (a
    // full build repaints the rows off screen too, which a deferring
    // page does not: only what the view shows is compared)
    assert_eq!(
        deferred(&skip),
        deferred_before,
        "the same rows deferred\n{FIX}"
    );
    for y in [1000.0, 2000.0] {
        both(&mut full, &mut skip, &format!("scrolled to {y}"), |page| {
            super::super::scroll(page, y);
        });
        assert_eq!(scene(&full), scene(&skip), "the scene at {y}\n{FIX}");
    }
}

#[test]
#[should_panic(expected = "neither is marked")]
fn a_deferred_node_free_rows_instance_changed_with_no_mark_is_refused_naming_the_row() {
    // Given: the last row deferred
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    assert!(deferred(&skip) > ROWS / 2, "rows defer");

    // When: its instance's styles replaced, equal, and nothing marked,
    // as a change that forgot its mark would leave it
    {
        let mut doc = skip.doc.borrow_mut();
        let doc = &mut *doc;
        let element = doc
            .arena
            .get_mut(last, "test")
            .element_mut()
            .expect("an element");
        let instance = element.instance.as_mut().expect("a node-free root");
        let values = instance.node_free_mut().expect("node-free values");
        let same = (**values.styles_rc()).clone();
        values.replace_styles(last, same, &mut doc.instances.writes);
        doc.note_change();
    }
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");
}

#[test]
#[should_panic(expected = "neither is marked")]
fn a_deferred_node_free_rows_member_restyled_otherwise_with_no_mark_is_refused_naming_the_row() {
    // Given: the last row deferred
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    assert!(deferred(&skip) > ROWS / 2, "rows defer");

    // When: its name given its cell's styles, a real change, and nothing
    // marked, as a restyle that forgot its mark would leave it
    {
        let mut doc = skip.doc.borrow_mut();
        let doc = &mut *doc;
        let element = doc
            .arena
            .get_mut(last, "test")
            .element_mut()
            .expect("an element");
        let instance = element.instance.as_mut().expect("a node-free root");
        let values = instance.node_free_mut().expect("node-free values");
        let mut styles = (**values.styles_rc()).clone();
        let (Some(computed), Some(used)) = styles.parent(3) else {
            panic!("the cell is styled");
        };
        styles.set(1, computed, used);
        assert!(
            !styles.same_as(values.styles_rc()),
            "the name's style changed"
        );
        values.replace_styles(last, styles, &mut doc.instances.writes);
        doc.note_change();
    }
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");
}
