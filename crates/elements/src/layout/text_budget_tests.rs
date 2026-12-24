//! When the budget calls for a trim, and how far.

use super::{Budget, GRACE, Trim};
use crate::layout::text_kept::Trimmed;

const CAP: usize = 1_000;

/// A trim's record: `held` held bytes, the rest unheld.
fn trimmed(held: usize) -> Trimmed {
    Trimmed {
        held,
        before: 0,
        after: 0,
    }
}

/// The next update's start, showing `shown` with `bytes` kept.
fn begin(budget: &mut Budget, shown: usize, bytes: usize) -> Option<Trim> {
    let update = budget.update + 1;
    budget.begin(update, shown, bytes)
}

/// `count` update starts, each showing `shown` with `bytes` kept; the
/// trims called for.
fn starts(budget: &mut Budget, count: usize, shown: usize, bytes: usize) -> Vec<Option<Trim>> {
    (0..count).map(|_| begin(budget, shown, bytes)).collect()
}

#[test]
fn an_update_start_under_the_cap_with_no_shrink_calls_for_no_trim() {
    // Given, When
    let mut budget = Budget::new(CAP);
    let trims = starts(&mut budget, 10, 100, CAP);

    // Then
    assert!(trims.iter().all(Option::is_none));
}

#[test]
fn an_update_start_over_the_cap_trims_to_three_quarters_from_what_the_last_update_did_not_ask() {
    // Given
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);

    // When
    let trim = begin(&mut budget, 100, CAP + 1);

    // Then
    assert_eq!(
        trim,
        Some(Trim {
            since: 1,
            target: 750,
            then_cap: false,
        })
    );
}

#[test]
fn the_cap_counts_from_the_held_bytes_the_last_trim_measured() {
    // Given: a trim that found 5,000 bytes held
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);
    budget.trimmed(trimmed(5_000));

    // When, Then
    assert_eq!(begin(&mut budget, 100, 5_000 + CAP), None);
    assert!(begin(&mut budget, 100, 5_000 + CAP + 1).is_some());
}

#[test]
fn at_most_one_insert_trim_runs_in_an_update() {
    // Given
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);

    // When
    let first = budget.inserted(CAP + 1);
    let second = budget.inserted(CAP + 2);
    begin(&mut budget, 100, 0);
    let next_update = budget.inserted(CAP + 1);

    // Then
    assert_eq!(
        (first.is_some(), second, next_update.is_some()),
        (true, None, true)
    );
}

#[test]
fn a_shrink_with_no_trim_before_trims_to_the_cap_when_seen_and_frees_what_came_before_it_grace_updates_later()
 {
    // Given: 100 shown, then 10, under the cap throughout
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);
    let seen_and_after = starts(
        &mut budget,
        1 + usize::try_from(GRACE).expect("small"),
        10,
        0,
    );

    // Then: the update that saw it (update 2) trims to the cap; nothing until GRACE updates after
    let cap_trim = Some(Trim {
        since: 1,
        target: 750,
        then_cap: false,
    });
    let freed = Some(Trim {
        since: 2,
        target: 0,
        then_cap: true,
    });
    let (last, wait) = seen_and_after[1..].split_last().expect("GRACE > 0");
    assert_eq!((seen_and_after[0], *last), (cap_trim, freed));
    assert!(wait.iter().all(Option::is_none));
}

#[test]
fn a_shrink_the_shown_count_comes_back_from_calls_for_no_trim() {
    // Given: a shrink seen, then the page back at half
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);
    begin(&mut budget, 10, 0);

    // When
    let trims = starts(&mut budget, 10, 50, 0);

    // Then: no shrink trim follows the cap trim the shrink's first update ran
    assert!(trims.iter().all(Option::is_none));
}

#[test]
fn after_a_shrink_trim_the_shrunk_count_is_the_new_peak() {
    // Given: a shrink freed
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);
    starts(&mut budget, 5, 10, 0);

    // When: the count stays where the shrink left it
    let trims = starts(&mut budget, 10, 10, 0);

    // Then
    assert!(trims.iter().all(Option::is_none));
}

#[test]
#[should_panic(expected = "the maps' update count and the budget's disagree")]
fn an_update_start_the_maps_count_differently_is_refused() {
    // Given
    let mut budget = Budget::new(CAP);

    // When: the maps say update 2 where the budget's first is 1
    budget.begin(2, 100, 0);
}

#[test]
fn a_fall_to_half_the_peak_is_no_shrink() {
    // Given, When
    let mut budget = Budget::new(CAP);
    begin(&mut budget, 100, 0);
    let trims = starts(&mut budget, 10, 50, 0);

    // Then
    assert!(trims.iter().all(Option::is_none));
}
