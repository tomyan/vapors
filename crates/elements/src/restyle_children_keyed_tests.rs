//! An inserted or removed child marks only the siblings that a
//! sibling-reaching selector's reached compound can match, by its key
//! (tag, id, classes; `SiblingKeys`), and every sibling when a reaching
//! compound has no key (entry 321, action 154). Each case is held to a
//! full restyle: the narrowed update's styles equal those of the same
//! tree restyled from scratch (and debug builds check every narrowed
//! restyle against a full one, `restyle_check.rs`).

use vapors_dom::{Dom, NodeId};
use vapors_text::FontSystem;

use crate::check::elements;
use crate::document::Document;
use crate::test_rows::viewport;

/// The rows under the list.
pub(super) const ROWS: usize = 6;

/// A list of `ROWS` rows of class `r`, each with a cell of class `c`,
/// mounted under `css` by one update; the list and its rows.
pub(super) fn mounted(css: &str) -> (Document, NodeId, Vec<NodeId>) {
    mounted_with(css, None)
}

/// As `mounted`, with the row at `other` of class `x` instead.
fn mounted_with(css: &str, other: Option<usize>) -> (Document, NodeId, Vec<NodeId>) {
    let mut doc = Document::new(FontSystem::bundle_only());
    // unscoped: a scoped sheet's selectors match only its components' elements
    doc.add_stylesheet("rows", css).expect("parses");
    let list = doc.create_element("div");
    doc.append(doc.body(), list);
    let rows = (0..ROWS).map(|_| row(&mut doc)).collect::<Vec<_>>();
    for (at, &row) in rows.iter().enumerate() {
        if other == Some(at) {
            doc.set_attribute(row, "class", "x");
        }
        doc.append(list, row);
    }
    doc.update(viewport()).expect("mounts");
    (doc, list, rows)
}

/// A detached row of class `r` with its cell.
pub(super) fn row(doc: &mut Document) -> NodeId {
    let row = doc.create_element("div");
    doc.set_attribute(row, "class", "r");
    let cell = doc.create_element("span");
    doc.set_attribute(cell, "class", "c");
    doc.append(row, cell);
    row
}

#[derive(Clone, Copy, Debug)]
enum Change {
    Insert,
    Remove,
}

/// Where among the rows the change is.
pub(super) const PLACES: [usize; 3] = [0, ROWS / 2, ROWS - 1];

/// Inserts a row before the row at `at`, or after the last for the
/// last place; or removes the row at `at`.
fn change(doc: &mut Document, (list, rows): (NodeId, &[NodeId]), change: Change, at: usize) {
    match change {
        Change::Insert => {
            let new = row(doc);
            let before = (at + 1 < ROWS).then(|| rows[at]);
            doc.insert_before(list, new, before);
        }
        Change::Remove => doc.remove(rows[at]),
    }
}

/// Every element's computed style, in document order.
pub(super) fn styles(doc: &Document) -> Vec<String> {
    elements(&doc.arena, doc.root())
        .into_iter()
        .map(|node| format!("{:?}", doc.computed_style(node)))
        .collect()
}

/// The narrowed update's styles against a full restyle of the same tree.
pub(super) fn assert_fresh(doc: &mut Document, case: &str) {
    doc.update(viewport()).expect("updates");
    let narrowed = styles(doc);
    doc.forget_kept();
    doc.update(viewport()).expect("updates from scratch");
    assert!(
        narrowed == styles(doc),
        "{case}: the narrowed restyle differs from a full one"
    );
}

/// Each selector reaching siblings, with a subject that matches the
/// rows and one that matches none of them.
pub(super) const SELECTORS: [(&str, &str); 7] = [
    (".r + .r", ".q + .q"),
    (".r ~ .r", ".q ~ .q"),
    (".r:nth-child(odd)", ".q:nth-child(odd)"),
    (".r:nth-last-child(2)", ".q:nth-last-child(2)"),
    (".r:first-child", ".q:first-child"),
    (".r:last-child", ".q:last-child"),
    (".r + .r .c", ".q + .q .c"),
];

/// Runs `then` after each change at each place under `css`, with the
/// retained rows and cells the change marked.
fn each_case(css: &str, then: impl Fn(&mut Document, &str, usize)) {
    for kind in [Change::Insert, Change::Remove] {
        for at in PLACES {
            let (mut doc, list, rows) = mounted(css);
            let retained: Vec<NodeId> = rows
                .iter()
                .flat_map(|&row| [row, doc.children(row)[0]])
                .collect();
            change(&mut doc, (list, &rows), kind, at);
            // a removal's marks are made with its run's (`restyle_removed_runs.rs`)
            doc.mark_removed_runs();
            let marks = doc.dirty.elements.iter().chain(&doc.dirty.roots);
            let marked = marks.filter(|node| retained.contains(node)).count();
            then(&mut doc, &format!("{css} {kind:?} at {at}"), marked);
        }
    }
}

#[test]
fn a_sibling_selector_matching_the_rows_restyles_as_a_full_restyle_does() {
    for (matching, _) in SELECTORS {
        each_case(
            &format!("{matching} {{ color: rgb(1 2 3); }}"),
            |doc, case, _| {
                assert_fresh(doc, case);
            },
        );
    }
}

#[test]
fn a_sibling_selector_matching_no_row_marks_no_sibling_and_restyles_as_a_full_restyle_does() {
    for (_, other) in SELECTORS {
        each_case(
            &format!("{other} {{ color: rgb(1 2 3); }}"),
            |doc, case, marked| {
                assert_eq!(marked, 0, "{case}: retained rows or cells marked");
                assert_fresh(doc, case);
            },
        );
    }
}

#[test]
fn removing_the_first_row_changes_the_next_rows_style_under_first_child() {
    // Given
    let (mut doc, list, rows) = mounted(".r:first-child { color: rgb(1 2 3); }");
    let before = format!("{:?}", doc.computed_style(rows[1]));

    // When
    change(&mut doc, (list, &rows), Change::Remove, 0);
    doc.update(viewport()).expect("updates");

    // Then: the marked sibling's style changed, as a full restyle has it
    let after = format!("{:?}", doc.computed_style(rows[1]));
    assert_ne!(
        before, after,
        "the new first row takes the first-child colour"
    );
    assert_eq!(
        doc.update_counts().elements_restyled,
        2,
        "the next row and, as its style changed, its cell"
    );
    assert_fresh(&mut doc, ".r:first-child Remove at 0");
}

/// Compounds a reached sibling is not keyed by: universal, `:not()`
/// alone, attributes alone, and a reaching selector nested in `:is()`.
const UNKEYED: [&str; 4] = [
    "*:first-child",
    ":not(.q):first-child",
    "[class]:first-child",
    ".c:is(.r + .r *)",
];

#[test]
fn a_reaching_compound_with_no_key_marks_the_siblings_as_before() {
    for unkeyed in UNKEYED {
        // Given: a keyed selector matching no row beside the unkeyed one
        let css = format!(".q + .q {{ color: rgb(4 5 6); }} {unkeyed} {{ color: rgb(1 2 3); }}");
        let (mut doc, list, rows) = mounted(&css);

        // When
        change(&mut doc, (list, &rows), Change::Remove, 0);
        doc.mark_removed_runs();

        // Then: the row after the removed one is marked
        let marked = doc.dirty.elements.len() + doc.dirty.roots.len();
        assert!(marked > 0, "{unkeyed}: no sibling marked");
        assert_fresh(&mut doc, unkeyed);
    }
}

#[test]
fn rows_under_sheets_whose_sibling_selectors_key_other_elements_restyle_only_the_inserted_rows() {
    // Given: the bench's shape, sibling selectors on column titles and a
    // switch's knob beside rows they cannot match
    let css = ".t:nth-child(1) { left: 24px; } .s + .k { left: 296px; } .r { height: 52px; }";
    let (mut doc, list, rows) = mounted(css);

    // When: two rows removed and two inserted
    change(&mut doc, (list, &rows), Change::Remove, 0);
    change(&mut doc, (list, &rows), Change::Remove, ROWS / 2);
    change(&mut doc, (list, &rows), Change::Insert, 1);
    change(&mut doc, (list, &rows), Change::Insert, ROWS - 1);

    // Then: no retained row is marked; only the inserted rows' elements restyle
    assert_eq!(doc.dirty.elements.len(), 0, "single sibling marks");
    doc.update(viewport()).expect("updates");
    assert_eq!(
        doc.update_counts().elements_restyled,
        4,
        "two inserted rows of two elements"
    );
}

#[test]
fn a_sibling_a_walk_skipped_that_takes_the_key_class_later_in_the_update_restyles() {
    // Given: the fourth row cannot match `.r ~ .r`
    let (mut doc, list, rows) = mounted_with(".r ~ .r { color: rgb(1 2 3); }", Some(3));
    let before = format!("{:?}", doc.computed_style(rows[3]));

    // When: a walk passes it, it takes the class, and a later walk stops there
    change(&mut doc, (list, &rows), Change::Insert, 0);
    doc.set_attribute(rows[3], "class", "r");
    change(&mut doc, (list, &rows), Change::Insert, 1);

    // Then: its style changed, as a full restyle has it
    doc.update(viewport()).expect("updates");
    assert_ne!(
        before,
        format!("{:?}", doc.computed_style(rows[3])),
        "the fourth row takes the colour"
    );
    assert_fresh(&mut doc, "the fourth row keyed after the first walk");
}
