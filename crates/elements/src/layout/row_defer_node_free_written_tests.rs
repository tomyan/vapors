//! The check after each pass of the deferred rows' instances
//! (`row_defer_written.rs`): it compares the rows of the instances
//! written alone, waits for a row with no box, takes the whole check
//! past half the rows, and keeps the writes of an update refused before
//! it. A write that forgets its mark is made by replacing an instance's
//! styles with an equal copy outside a restyle.

use std::panic::{AssertUnwindSafe, catch_unwind};

use rustc_hash::FxHashSet;
use vapors_dom::{Dom, NodeId};

use super::super::{Page, VIEWPORT, both};
use super::{FIX, ROWS, TEMPLATE, pages, record};
use crate::ElementError;
use crate::document::Document;

/// The check's counts on `page`: times run, instances compared one by
/// one, and whole checks.
fn counts(page: &Page) -> [usize; 3] {
    let doc = page.doc.borrow();
    let rows = doc.row_defer.rows.borrow();
    [rows.checks, rows.compared, rows.whole_checks]
}

/// `page`'s counts after `step`, less those before it.
fn counted(page: &mut Page, step: impl FnOnce(&mut Page)) -> [usize; 3] {
    let before = counts(page);
    step(page);
    let after = counts(page);
    [0, 1, 2].map(|at| after[at] - before[at])
}

/// `root`'s instance given an equal copy of its styles and no mark, as a
/// change that forgot its mark leaves it; the document told of a change.
pub(super) fn written_unmarked(doc: &mut Document, root: NodeId) {
    let element = doc.arena.get_mut(root, "test").element_mut();
    let instance = element
        .and_then(|e| e.instance.as_mut())
        .expect("an instance root");
    let values = instance.node_free_mut().expect("node-free values");
    let same = (**values.styles_rc()).clone();
    values.replace_styles(root, same, &mut doc.instances.writes);
    doc.note_change();
}

/// The message of the panic `run` ends in.
pub(super) fn panic_of(run: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("the update is refused");
    let text = payload.downcast_ref::<String>().cloned();
    text.unwrap_or_else(|| (*payload.downcast_ref::<&str>().expect("a message")).to_owned())
}

/// Both pages updated with `sheet` added.
fn with_sheet(full: &mut Page, skip: &mut Page, sheet: &str) {
    both(full, skip, "a sheet added", |page| {
        page.doc
            .borrow_mut()
            .add_stylesheet("written.css", sheet)
            .expect("parses");
    });
}

const HOT_ROW: &str = "[data-hot] .fname { color: rgb(200 0 0); }";

#[test]
fn a_restyle_of_one_deferred_rows_instance_is_compared_alone() {
    // Given: the last row deferred
    let (mut full, mut skip) = pages();
    with_sheet(&mut full, &mut skip, HOT_ROW);

    // When: its name restyled by an attribute on its root
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "the last row made hot", |page| {
            let last = page.rows[ROWS - 1];
            page.doc.borrow_mut().set_attribute(last, "data-hot", "1");
        });
    });

    // Then
    assert!(checks >= 1, "the check ran\n{FIX}");
    assert_eq!(
        [compared, whole],
        [1, 0],
        "one instance compared, no whole check\n{FIX}"
    );
}

#[test]
fn a_restyle_of_a_built_rows_instance_compares_nothing() {
    // Given: the first row built, on screen
    let (mut full, mut skip) = pages();
    with_sheet(&mut full, &mut skip, HOT_ROW);

    // When
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "the first row made hot", |page| {
            let first = page.rows[0];
            page.doc.borrow_mut().set_attribute(first, "data-hot", "1");
        });
    });

    // Then: its root has no deferred row, and is dropped unread
    assert!(checks >= 1, "the check ran\n{FIX}");
    assert_eq!([compared, whole], [0, 0], "nothing compared\n{FIX}");
}

#[test]
fn a_restyle_of_every_rows_instance_takes_the_whole_check() {
    // Given
    let (mut full, mut skip) = pages();

    // When: every name restyled, more roots than half the rows
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "every name made hot", |page| {
            let list = page.list;
            page.doc
                .borrow_mut()
                .set_attribute(list, "class", "list hot");
        });
    });

    // Then
    assert!(checks >= 1, "the check ran\n{FIX}");
    assert_eq!(compared, 0, "none compared one by one\n{FIX}");
    assert!(whole >= 1, "the whole check ran\n{FIX}");
}

#[test]
fn an_unmarked_write_to_a_deferred_rows_instance_is_found_by_the_narrowed_check() {
    // Given: the last row deferred, its instance written with no mark
    let (_, mut skip) = pages();
    let last = skip.rows[ROWS - 1];
    written_unmarked(&mut skip.doc.borrow_mut(), last);

    // When
    let mut message = String::new();
    let [_, compared, whole] = counted(&mut skip, |skip| {
        message = panic_of(|| drop(skip.doc.borrow_mut().update(VIEWPORT).map(|_| ())));
    });

    // Then: refused naming the row, found by comparing the one root
    let named =
        format!("deferred row {last:?} holds node-free instance {last:?} with other styles");
    assert!(message.contains(&named), "{message}\n{FIX}");
    assert_eq!(
        [compared, whole],
        [1, 0],
        "found by the narrowed check\n{FIX}"
    );
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "the narrowed and whole checks of the deferred rows' instances disagree")]
fn a_narrowed_check_that_missed_a_write_fails_the_debug_builds_whole_check() {
    // Given: a write to the last row's instance, which the narrowed check
    // has not read
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    let mut doc = skip.doc.borrow_mut();
    written_unmarked(&mut doc, last);

    // When: the whole check held to a narrowed answer of nothing
    let boxed = |_| true;
    doc.row_defer
        .rows
        .borrow_mut()
        .assert_agrees(&doc.arena, &boxed, &[]);
}

#[test]
fn a_written_instance_whose_row_has_no_box_is_compared_once_it_has_one() {
    // Given: the last row's instance written with no mark
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    let mut doc = skip.doc.borrow_mut();
    written_unmarked(&mut doc, last);
    let written = std::mem::take(&mut doc.instances.writes);
    let mut rows = doc.row_defer.rows.borrow_mut();
    let whole_before = rows.whole_checks;

    // When: checked while no row has a box, then once each has one
    let hidden = rows.written_mismatches(&doc.arena, &|_| false, written);
    let compared_hidden = rows.compared;
    let shown = rows.written_mismatches(&doc.arena, &|_| true, FxHashSet::default());

    // Then: it waited, and was found with no write since
    assert!(hidden.is_empty(), "nothing with no box: {hidden:?}\n{FIX}");
    assert_eq!(compared_hidden, 0, "nothing compared while hidden\n{FIX}");
    assert_eq!(
        shown,
        vec![(last, last, "other styles")],
        "found once shown\n{FIX}"
    );
    let whole = rows.whole_checks - whole_before;
    assert_eq!(whole, 0, "found by the narrowed check\n{FIX}");
}

#[test]
#[should_panic(expected = "neither is marked")]
fn an_unmarked_write_before_a_refused_update_is_refused_at_the_next() {
    // Given: the last row's instance written with no mark, and a refusal
    // the next update returns before its passes
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    {
        let mut doc = skip.doc.borrow_mut();
        written_unmarked(&mut doc, last);
        let refusal = ElementError::Refused("a hit test refused, for the test".into());
        doc.scene_hits.refused.borrow_mut().push(refusal);
    }
    let refused = skip.doc.borrow_mut().update(VIEWPORT).map(|_| ());
    assert!(refused.is_err(), "the first update is refused");

    // When, Then: the write is read at the next update's check
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");
}

#[test]
fn deferred_instance_rows_reordered_show_as_the_full_build_and_compare_nothing() {
    // Given
    let (mut full, mut skip) = pages();

    // When: the last row moved before the 31st
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "the last row moved up", |page| {
            let last = page.rows.pop().expect("a row");
            page.doc
                .borrow_mut()
                .insert_before(page.list, last, Some(page.rows[30]));
            page.rows.insert(30, last);
        });
    });

    // Then: no instance written
    assert!(checks >= 1, "the check ran\n{FIX}");
    assert_eq!([compared, whole], [0, 0], "nothing compared\n{FIX}");
}

#[test]
fn deferred_instance_rows_removed_and_added_show_as_the_full_build_and_compare_the_added_alone() {
    // Given
    let (mut full, mut skip) = pages();

    // When: the 51st row removed and a new one added at the end
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "a row removed and one added", |page| {
            let removed = page.rows.remove(50);
            let mut doc = page.doc.borrow_mut();
            doc.remove(removed);
            let added = doc.mount_instance(&TEMPLATE, record(ROWS));
            doc.append(page.list, added);
            page.rows.push(added);
        });
    });

    // Then: the added row's first styles are a write, compared with the
    // record it is deferred with in the same pass
    assert!(checks >= 1, "the check ran\n{FIX}");
    assert_eq!(
        [compared, whole],
        [1, 0],
        "the added row compared alone\n{FIX}"
    );
}
