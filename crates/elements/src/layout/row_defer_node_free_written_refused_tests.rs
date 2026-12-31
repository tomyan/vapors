//! The check after each pass (`row_defer_written.rs`) refusing what a
//! change that forgot its mark leaves: found by the narrowed check, and
//! by the debug builds' whole check when the narrowed one missed it;
//! a row with no box waited for; writes kept past an update refused
//! before its check, including the refused restyle's own.

use rustc_hash::FxHashSet;
use vapors_dom::Dom;

use super::super::VIEWPORT;
use super::written::{counted, panic_of, written_unmarked};
use super::{FIX, ROWS, pages};
use crate::ElementError;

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
fn a_refused_restyle_of_a_deferred_rows_instance_records_its_write() {
    // Given: the last row deferred, and a sheet whose rule for its name
    // the restyle refuses once the row has the attribute
    let (_, skip) = pages();
    let last = skip.rows[ROWS - 1];
    let mut doc = skip.doc.borrow_mut();
    let sheet = "[data-bad] { --w: red; } [data-bad] .fname { width: var(--w); }";
    doc.add_stylesheet("refused.css", sheet).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    assert!(
        doc.instances.writes.is_empty(),
        "the check read every write"
    );

    // When: the restyle of its instance is refused, emptying its styles
    doc.set_attribute(last, "data-bad", "1");
    let refused = doc
        .update(VIEWPORT)
        .map(|_| ())
        .expect_err("the restyle is refused");

    // Then: the update ended before its check, and the write waits for it
    assert!(
        format!("{refused:?}").contains("var() substitution"),
        "{refused:?}"
    );
    assert!(
        doc.instances.writes.contains(&last),
        "the refused write recorded\n{FIX}"
    );
}

#[test]
fn a_real_restyle_that_left_no_mark_is_found_by_the_narrowed_check() {
    // Given: the last two rows deferred, and a sheet restyling a row's
    // name after a row with an attribute, which reaches the last row
    // through its sibling's write (`restyle.rs` `mark_changed`); the
    // restyle's own mark on the root (`instance_restyle.rs`) would have
    // the row decided again, and the test flag suppresses it
    let (_, mut skip) = pages();
    let (before, last) = (skip.rows[ROWS - 2], skip.rows[ROWS - 1]);
    {
        let mut doc = skip.doc.borrow_mut();
        let sheet = "[data-on] + .frow .fname { color: rgb(200 0 0); }";
        doc.add_stylesheet("after.css", sheet).expect("parses");
        doc.update(VIEWPORT).expect("updates");
        doc.instances.unmarked_restyles = true;
        doc.set_attribute(before, "data-on", "1");
    }

    // When: the last row's name restyled, its mark suppressed
    let mut message = String::new();
    let [_, compared, whole] = counted(&mut skip, |skip| {
        message = panic_of(|| drop(skip.doc.borrow_mut().update(VIEWPORT).map(|_| ())));
    });

    // Then
    let named =
        format!("deferred row {last:?} holds node-free instance {last:?} with other styles");
    assert!(message.contains(&named), "{message}\n{FIX}");
    assert_eq!(
        [compared, whole],
        [1, 0],
        "found by the narrowed check\n{FIX}"
    );
}
