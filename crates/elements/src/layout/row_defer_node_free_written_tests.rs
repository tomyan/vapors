//! The check after each pass of the deferred rows' instances
//! (`row_defer_written.rs`) on changes that keep their marks: it
//! compares the rows of the instances written alone and takes the
//! whole check past half the rows. The helpers here make a write that
//! forgets its mark, by replacing an instance's styles with an equal
//! copy outside a restyle (`row_defer_node_free_written_refused_tests.rs`).

use std::panic::{AssertUnwindSafe, catch_unwind};

use vapors_dom::{Dom, NodeId};

use super::super::{Page, both};
use super::{FIX, ROWS, TEMPLATE, pages, record};
use crate::document::Document;

/// The check's counts on `page`: times run, instances compared one by
/// one, and whole checks.
fn counts(page: &Page) -> [usize; 3] {
    let doc = page.doc.borrow();
    let rows = doc.row_defer.rows.borrow();
    [rows.checks, rows.compared, rows.whole_checks]
}

/// Times the debug builds' whole check ran beside the check on `page`.
#[cfg(debug_assertions)]
fn oracle_runs(page: &Page) -> usize {
    page.doc.borrow().row_defer.rows.borrow().oracle_runs
}

/// `page`'s counts after `step`, less those before it.
pub(super) fn counted(page: &mut Page, step: impl FnOnce(&mut Page)) -> [usize; 3] {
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
    let same = instance.styles().expect("node-free styles").clone();
    instance.replace_styles(root, same, &mut doc.instances.writes);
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

    #[cfg(debug_assertions)]
    let oracle_before = oracle_runs(&skip);

    // When: its name restyled by an attribute on its root
    let [checks, compared, whole] = counted(&mut skip, |skip| {
        both(&mut full, skip, "the last row made hot", |page| {
            let last = page.rows[ROWS - 1];
            page.doc.borrow_mut().set_attribute(last, "data-hot", "1");
        });
    });

    // Then
    assert!(checks >= 1, "the check ran\n{FIX}");
    #[cfg(debug_assertions)]
    assert_eq!(
        oracle_runs(&skip) - oracle_before,
        checks,
        "the whole check beside each\n{FIX}"
    );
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
