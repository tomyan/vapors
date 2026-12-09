use super::{Places, parts};
use crate::order_splice::Edit;
use crate::paint_order::{Stacking, Stackings, Step};

fn edit(at: usize, inserted: usize) -> Edit {
    Edit {
        at,
        removed: 0,
        inserted: vec![Step::Box(9); inserted],
    }
}

#[test]
fn places_claimed_by_one_owner_twice_are_kept() {
    // Given
    let mut places = Places::default();

    // When
    let first = places.claim(4, &[edit(10, 1), edit(12, 1)]);
    let again = places.claim(4, &[edit(10, 2)]);

    // Then
    assert_eq!((first, again), (Ok(()), Ok(())));
}

#[test]
fn a_place_claimed_by_a_second_owner_declines() {
    // Given
    let mut places = Places::default();
    places.claim(4, &[edit(10, 1)]).expect("first owner");

    // When
    let second = places.claim(5, &[edit(10, 1)]);

    // Then
    assert_eq!(second, Err(crate::SpliceDecline::OwnersShareAPlace));
}

#[test]
fn a_removal_at_another_owners_place_claims_nothing() {
    // Given
    let mut places = Places::default();
    places.claim(4, &[edit(10, 1)]).expect("first owner");

    // When: an edit that puts nothing in
    let second = places.claim(5, &[edit(10, 0)]);

    // Then
    assert_eq!(second, Ok(()));
}

#[test]
fn a_run_is_cut_where_positioned_and_in_flow_slots_meet() {
    // Given: slots 0, 1 in flow, 2, 3 positioned, 4 in flow
    let positioned = Stacking {
        positioned: true,
        ..Stacking::default()
    };
    let stackings = Stackings::from_slots(vec![
        Some(Stacking::default()),
        Some(Stacking::default()),
        Some(positioned),
        Some(positioned),
        Some(Stacking::default()),
    ]);

    // When
    let cut = parts(&stackings, &[0, 1, 2, 3, 4], 0..5);

    // Then
    assert_eq!(cut, vec![(0..2, false), (2..4, true), (4..5, false)]);
}
