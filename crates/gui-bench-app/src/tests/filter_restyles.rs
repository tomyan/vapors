//! Hiding and showing the refunded orders restyles only the rows put
//! in: the rows kept beside them are reached by the sheets' sibling
//! selectors (`.col-title:nth-child(n)`, `.switch:checked + .knob`),
//! whose compounds no order row can match (entry 321, action 154;
//! `vapors_elements`' `SiblingKeys`). Before, each click restyled every
//! kept row.

use super::behaviour_top::centre_of;
use super::support::*;

/// The refunded status's checkbox, as the benchmark clicks it.
const REFUNDED: usize = 3;

/// Elements restyled by a hide and by the show after it, with `rows` orders.
fn restyled(rows: usize) -> (usize, usize) {
    let mounted = with_rows(rows);
    let mut counts = Vec::new();
    for _ in 0..2 {
        click(&mounted, centre_of(&mounted, "check", REFUNDED));
        counts.push(mounted.document.borrow().update_counts().elements_restyled);
    }
    (counts[0], counts[1])
}

#[test]
fn a_hide_restyles_as_many_elements_whatever_the_rows_kept() {
    // Given, When: twice as many orders, so twice as many rows kept
    let (few, _) = restyled(40);
    let (many, _) = restyled(80);

    // Then
    assert_eq!(
        few, many,
        "a hide restyled {few} with 40 orders and {many} with 80"
    );
}

/// The elements a row put in restyles: its root alone. It mounts as a
/// compact row whose 12 other elements (`ui/order_row.wisp` has 13)
/// take their template's kept styles; 13 when order rows mounted with
/// nodes, before compact rows were selected by default (2026-12-31).
const RESTYLED_PER_ROW_PUT_IN: usize = 1;

#[test]
fn a_show_restyles_the_rows_it_puts_in_and_no_row_kept() {
    // Given, When: every fourth order from 1 is refunded, so 10 rows put
    // back in of 40 orders and 20 of 80
    let (_, few) = restyled(40);
    let (_, many) = restyled(80);

    // Then: the 10 more rows put in are all that more orders restyle
    assert_eq!(
        many - few,
        10 * RESTYLED_PER_ROW_PUT_IN,
        "a show restyled {few} with 40 orders and {many} with 80"
    );
}
