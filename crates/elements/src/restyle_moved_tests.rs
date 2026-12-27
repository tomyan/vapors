//! A row moved under the same parent keeps its subtree's styles unless
//! a sibling-reaching selector's reached compound can match it: its
//! parent, ancestors, attributes, states and bindings are the ones its
//! kept styles were computed from, and only its siblings changed. Each
//! case is held to a full restyle (and debug builds check every
//! narrowed restyle against a full one, `restyle_check.rs`).

use vapors_css::tree::States;
use vapors_dom::{Dom, NodeId};

use super::keyed_tests::{PLACES, ROWS, SELECTORS, mounted, row, styles};
use crate::document::Document;
use crate::test_rows::viewport;

/// Runs the update and returns how many elements it restyled.
fn restyled(doc: &mut Document) -> usize {
    doc.update(viewport()).expect("updates");
    doc.update_counts().elements_restyled
}

/// Asserts the kept styles equal those of a restyle from scratch.
fn assert_fresh(doc: &mut Document, case: &str) {
    let narrowed = styles(doc);
    doc.forget_kept();
    doc.update(viewport()).expect("updates from scratch");
    assert!(
        narrowed == styles(doc),
        "{case}: the narrowed restyle differs from a full one"
    );
}

/// Whether `node` or its cell is marked for restyle.
fn marked(doc: &Document, node: NodeId) -> bool {
    let cell = doc.children(node)[0];
    let mut marks = doc.dirty.elements.iter().chain(&doc.dirty.roots);
    marks.any(|&mark| mark == node || mark == cell)
}

/// The colour of `node`'s computed style, as `Debug` shows it.
fn colour(doc: &Document, node: NodeId) -> String {
    let style = doc.computed_style(node).expect("styled");
    format!("{:?}", style.color())
}

#[test]
fn reversing_the_rows_under_sheets_with_no_sibling_selector_restyles_no_element() {
    // Given
    let (mut doc, list, rows) = mounted(".r { color: red } .c { color: blue }");

    // When
    for &row in rows.iter().rev() {
        doc.append(list, row);
    }

    // Then
    assert_eq!(restyled(&mut doc), 0, "elements restyled by the reorder");
    assert_fresh(&mut doc, "reversed rows");
}

#[test]
fn a_moved_row_a_sibling_selector_can_match_is_marked_with_its_cell() {
    for (matching, _) in SELECTORS {
        for at in PLACES {
            // Given
            let (mut doc, list, rows) = mounted(&format!("{matching} {{ color: red }}"));

            // When
            doc.insert_before(list, rows[at], Some(rows[(at + 2) % ROWS]));

            // Then
            assert!(
                marked(&doc, rows[at]),
                "{matching} at {at}: the moved row is not marked"
            );
            doc.update(viewport()).expect("updates");
            assert_fresh(&mut doc, &format!("{matching} moved at {at}"));
        }
    }
}

#[test]
fn a_moved_row_no_sibling_selector_can_match_is_not_marked() {
    for (_, other) in SELECTORS {
        for at in PLACES {
            // Given
            let (mut doc, list, rows) =
                mounted(&format!("{other} {{ color: red }} .r {{ color: blue }}"));

            // When
            doc.insert_before(list, rows[at], Some(rows[(at + 2) % ROWS]));

            // Then
            assert!(
                !marked(&doc, rows[at]),
                "{other} at {at}: the moved row is marked"
            );
            doc.update(viewport()).expect("updates");
            assert_fresh(&mut doc, &format!("{other} moved at {at}"));
        }
    }
}

#[test]
fn a_row_moved_to_another_parent_takes_the_styles_under_it() {
    // Given
    let (mut doc, _, rows) = mounted(".other .c { color: green }");
    let other = doc.create_element("div");
    doc.set_attribute(other, "class", "other");
    doc.append(doc.body(), other);
    doc.update(viewport()).expect("updates");

    // When
    doc.append(other, rows[2]);
    doc.update(viewport()).expect("updates");

    // Then
    let cell = doc.children(rows[2])[0];
    assert_ne!(
        colour(&doc, cell),
        colour(&doc, doc.children(rows[0])[0]),
        "the cell kept its old colour"
    );
    assert_fresh(&mut doc, "moved to another parent");
}

#[test]
fn a_moved_row_whose_parent_changes_style_in_the_same_update_inherits_the_new_style() {
    // Given: a state on the list marks the list alone, so the moved row
    // takes the new colour only as a child of a parent whose style changed
    let (mut doc, list, rows) = mounted("body > div:focus { color: red }");

    // When
    doc.insert_before(list, rows[4], Some(rows[0]));
    doc.set_flag_on(States::FOCUS, Some(list));
    let only_list = !doc.dirty.all && doc.dirty.roots.is_empty() && doc.dirty.elements == [list];
    assert!(
        only_list,
        "more than the list is marked: the case is not the inherited path"
    );
    doc.update(viewport()).expect("updates");

    // Then
    let cell = doc.children(rows[4])[0];
    assert_eq!(
        colour(&doc, cell),
        colour(&doc, list),
        "the cell did not inherit the list's new colour"
    );
    assert_fresh(&mut doc, "parent restyled with the move");
}

#[test]
fn a_moved_row_whose_class_or_inline_style_changes_in_the_same_update_restyles() {
    for (name, value) in [("class", "r x"), ("style", "color: rgb(1, 2, 3)")] {
        // Given
        let (mut doc, list, rows) = mounted(".x { color: red }");
        let before = colour(&doc, rows[1]);

        // When
        doc.insert_before(list, rows[1], None);
        doc.set_attribute(rows[1], name, value);
        doc.update(viewport()).expect("updates");

        // Then
        assert_ne!(
            colour(&doc, rows[1]),
            before,
            "{name}: the moved row kept its old colour"
        );
        assert_fresh(&mut doc, &format!("{name} changed with the move"));
    }
}

#[test]
// the insert marks the row; `mark_moved_within`'s no-kept-style guard is
// not what this case decides
fn a_row_inserted_and_moved_in_one_update_is_styled() {
    // Given
    let (mut doc, list, rows) = mounted(".r { color: red }");

    // When
    let new = row(&mut doc);
    doc.append(list, new);
    doc.insert_before(list, new, Some(rows[0]));
    doc.update(viewport()).expect("updates");

    // Then
    assert_eq!(colour(&doc, new), colour(&doc, rows[0]));
    assert_fresh(&mut doc, "inserted then moved");
}

#[test]
fn a_moved_row_under_has_or_empty_sheets_restyles_as_a_full_restyle_does() {
    for css in [".r:has(.c) { color: red }", ".r:empty { color: red }"] {
        // Given
        let (mut doc, list, rows) = mounted(css);

        // When
        doc.insert_before(list, rows[3], Some(rows[0]));

        // Then
        let covered = marked(&doc, rows[3]) || doc.dirty.all || doc.dirty.roots.contains(&list);
        assert!(
            covered,
            "{css}: neither the moved row nor its list is marked"
        );
        doc.update(viewport()).expect("updates");
        assert_fresh(&mut doc, css);
    }
}
