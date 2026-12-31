//! A calc handle is held while any element that registered it holds
//! it: elements that share one style share its calcs' handles, and the
//! handle leaves the table with the last of them, whatever the order.

use vapors_css::value::{Calc, Length, LengthUnit};
use vapors_dom::NodeId;

use super::Calcs;

const HANDLE: usize = 0x1000;
const FIRST: u64 = 1;
const SECOND: u64 = 2;

/// `calc(percent% + px)`.
fn calc(percent: f64, px: f64) -> Calc {
    let share = Length {
        value: percent,
        unit: LengthUnit::Percent,
    };
    Calc::Sum(vec![Calc::Length(share), Calc::Length(Length::px(px))])
}

fn node(index: u64) -> NodeId {
    NodeId(index)
}

/// Registers `calc` for each of `nodes` under [`HANDLE`], in order.
fn registered(calcs: &mut Calcs, nodes: &[u64], calc: &Calc) {
    for &index in nodes {
        calcs.register(node(index), HANDLE, calc, "width", &|| {
            format!("<div #{index}>")
        });
    }
}

/// What layout gets for [`HANDLE`] against a 100 px basis, or `None`
/// when the table does not hold it.
fn resolved(calcs: &Calcs) -> Option<f32> {
    resolved_at(calcs, HANDLE)
}

/// [`resolved`] for `handle`.
fn resolved_at(calcs: &Calcs, handle: usize) -> Option<f32> {
    calcs.begin();
    let px = calcs.resolve(std::ptr::without_provenance(handle), 100.0);
    calcs.failure().is_none().then_some(px)
}

#[test]
fn a_shared_handle_resolves_until_its_last_owner_is_forgotten_in_either_order() {
    for (gone, left) in [(FIRST, SECOND), (SECOND, FIRST)] {
        // Given: two elements registered one calc under one handle
        let mut calcs = Calcs::default();
        registered(&mut calcs, &[FIRST, SECOND], &calc(20.0, 4.0));

        // When: one is forgotten
        calcs.forget(node(gone));

        // Then: the other's calc still resolves (20% of 100 px + 4 px),
        // and the handle goes with it
        assert_eq!(resolved(&calcs), Some(24.0), "#{gone} forgotten first");
        calcs.forget(node(left));
        assert_eq!(resolved(&calcs), None, "#{left} was the last owner");
    }
}

#[test]
fn an_element_registered_again_is_still_one_owner() {
    // Given: the first element registered twice, then a second
    let mut calcs = Calcs::default();
    registered(&mut calcs, &[FIRST, FIRST, SECOND], &calc(20.0, 4.0));

    // When: the second is forgotten
    calcs.forget(node(SECOND));

    // Then: the first holds the handle once, so forgetting it once frees it
    assert_eq!(
        calcs.by_node[&node(FIRST)].len(),
        1,
        "one registration kept"
    );
    assert_eq!(resolved(&calcs), Some(24.0));
    calcs.forget(node(FIRST));
    assert_eq!(resolved(&calcs), None);
}

#[test]
fn the_last_owner_forgotten_leaves_nothing_in_the_table() {
    // Given
    let mut calcs = Calcs::default();
    registered(&mut calcs, &[FIRST, SECOND], &calc(20.0, 4.0));

    // When
    calcs.forget(node(SECOND));
    calcs.forget(node(FIRST));

    // Then
    assert!(calcs.by_handle.is_empty(), "no handle is held");
    assert!(calcs.by_node.is_empty(), "no element holds a handle");
}

#[test]
fn an_address_taken_by_another_calc_after_its_last_owner_resolves_to_the_new_calc() {
    // Given: two owners of one calc, both forgotten, its address freed
    let mut calcs = Calcs::default();
    registered(&mut calcs, &[FIRST, SECOND], &calc(20.0, 4.0));
    calcs.forget(node(FIRST));
    calcs.forget(node(SECOND));

    // When: a new element's other calc takes the same address
    registered(&mut calcs, &[3], &calc(50.0, 0.0));

    // Then: layout gets the new calc, not the freed one
    assert_eq!(resolved(&calcs), Some(50.0));
}

#[test]
fn an_address_another_calc_took_before_its_owner_was_forgotten_stays_the_new_calcs() {
    // Given: the first element's calc freed (its style replaced in a
    // restyle) and its address taken by the second's other calc before
    // the first is kept again
    let mut calcs = Calcs::default();
    registered(&mut calcs, &[FIRST], &calc(20.0, 4.0));
    registered(&mut calcs, &[SECOND], &calc(50.0, 0.0));

    // When: the first is forgotten
    calcs.forget(node(FIRST));

    // Then: the second's calc stays, and goes with the second
    assert_eq!(resolved(&calcs), Some(50.0));
    calcs.forget(node(SECOND));
    assert_eq!(resolved(&calcs), None);
}

#[test]
fn an_equal_calc_at_an_address_freed_before_its_owner_was_forgotten_joins_and_stays() {
    // Given: the first element's calc freed (its style replaced in a
    // restyle) and its address taken by the second's equal calc before
    // the first is kept again
    let mut calcs = Calcs::default();
    registered(&mut calcs, &[FIRST, SECOND], &calc(20.0, 4.0));
    assert_eq!(calcs.by_handle[&HANDLE].owners, 2, "the equal calc joins");

    // When: the first is kept again with its new calc at another address
    calcs.forget(node(FIRST));
    assert_eq!(calcs.by_handle[&HANDLE].owners, 1, "the first has left");
    let moved = HANDLE + 0x100;
    calcs.register(node(FIRST), moved, &calc(50.0, 0.0), "width", &String::new);

    // Then: each address resolves to its own calc; the shared one goes
    // with the second, the moved one stays with the first
    assert_eq!(
        (resolved(&calcs), resolved_at(&calcs, moved)),
        (Some(24.0), Some(50.0))
    );
    calcs.forget(node(SECOND));
    assert_eq!(
        (resolved(&calcs), resolved_at(&calcs, moved)),
        (None, Some(50.0))
    );
}
