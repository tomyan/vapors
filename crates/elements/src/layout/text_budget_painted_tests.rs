//! The paint that hides text trims it to a quarter of the cap at once,
//! before the update that would first see the shrink.

use super::{Budget, GRACE, Trim};

const CAP: usize = 1_000;

/// The next update's start, the last paint having shown `shown`.
fn begin(budget: &mut Budget, shown: usize) -> Option<Trim> {
    let update = budget.update + 1;
    budget.begin(update, shown, 0)
}

/// A budget whose updates have shown 100 texts.
fn showing_100() -> Budget {
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100);
    begin(&mut budget, 100);
    budget
}

#[test]
fn a_paint_showing_under_half_the_peak_trims_unheld_text_to_a_quarter_of_the_cap_at_once() {
    // Given
    let budget = showing_100();

    // When
    let trim = budget.painted(49);

    // Then
    assert_eq!(
        trim,
        Some(Trim {
            since: budget.update,
            target: CAP / 4,
            then_cap: false,
        })
    );
}

#[test]
fn a_paint_showing_half_the_peak_or_more_trims_nothing() {
    // Given
    let budget = showing_100();

    // When, Then
    assert_eq!(budget.painted(50), None);
    assert_eq!(budget.painted(100), None);
}

#[test]
fn the_first_paint_trims_nothing() {
    // Given
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 0);

    // When, Then
    assert_eq!(budget.painted(10), None);
}

#[test]
fn a_paint_after_the_update_that_saw_the_shrink_trims_nothing_more() {
    // Given
    let mut budget = showing_100();
    budget.painted(10);
    begin(&mut budget, 10);

    // When, Then
    assert_eq!(budget.painted(10), None);
}

#[test]
fn the_shrink_trim_still_comes_grace_updates_after_the_update_that_sees_the_shrink() {
    // Given
    let mut budget = showing_100();
    budget.painted(10);
    let seen = budget.update + 1;

    // When
    let trims: Vec<Option<Trim>> = (0..=GRACE).map(|_| begin(&mut budget, 10)).collect();

    // Then
    let last = trims.last().copied().flatten();
    assert_eq!(
        last,
        Some(Trim {
            since: seen,
            target: 0,
            then_cap: true,
        })
    );
    assert!(trims[1..trims.len() - 1].iter().all(Option::is_none));
}

#[test]
fn a_paint_after_the_shrink_trim_trims_nothing() {
    // Given
    let mut budget = showing_100();
    budget.painted(10);
    for _ in 0..=GRACE {
        begin(&mut budget, 10);
    }

    // When, Then
    assert_eq!(budget.painted(10), None);
}
