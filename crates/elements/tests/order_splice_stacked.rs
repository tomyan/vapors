//! A box with a positive z-index put in or taken out on its own, as
//! gui-bench's Export menu is, is spliced into or out of the kept paint
//! order in place of walking the whole tree
//! (`docs/plans/splice-d-stacked.md`). Every other stacked change
//! declines with the reason it gave before. Each case also matches a
//! full update through the oracle, and a debug build compares every
//! spliced order with one walked afresh (`kept_order_check.rs`).

use crate::support;

use support::menu_page::{ITEM_POINT, MenuPage, menu_page};
use support::splice_page::{DECLINED_WALK, SPLICED, many_rows, matches_full, order, updated};
use vapors_elements::SpliceDecline;

/// A page with a menu opened under `classes`, updated.
fn opened(
    classes: &[(&str, &str)],
    menu_class: &str,
    item_class: &str,
) -> (MenuPage, vapors_dom::NodeId) {
    let page = menu_page(8, classes);
    let menu = page.open(menu_class, item_class);
    updated(&page.rows);
    (page, menu)
}

#[test]
fn opening_a_menu_above_the_page_splices_it_in() {
    // Given
    let page = menu_page(8, &[]);

    // When
    page.open("", "");
    let counts = updated(&page.rows);

    // Then: no walk, one splice, and the menu's first item is hit over the rows
    assert_eq!(order(&counts), SPLICED);
    let doc = page.rows.doc.borrow();
    let hit = doc.painted().expect("painted").hit(ITEM_POINT);
    assert_eq!(
        hit.and_then(|node| doc.parent(node))
            .and_then(|node| doc.parent(node)),
        Some(page.anchor)
    );
    drop(doc);
    matches_full(&page.rows, "menu opened");
}

#[test]
fn closing_the_menu_splices_it_out() {
    // Given
    let (page, menu) = opened(&[], "", "");

    // When
    page.close(menu);
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "menu closed");
}

#[test]
fn closing_a_menu_under_a_higher_layer_splices_it_out() {
    // Given: a row above the menu, so the menu is not the last layer
    let (page, menu) = opened(&[("3", "higher")], "", "");

    // When
    page.close(menu);
    let counts = updated(&page.rows);

    // Then: a removal is taken out by place, wherever it lies
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "menu under a higher row closed");
}

#[test]
fn opening_and_closing_a_menu_over_many_rows_splices_both() {
    // Given
    let page = menu_page(many_rows(), &[]);

    // When
    let menu = page.open("", "");
    let opened = updated(&page.rows);
    page.close(menu);
    let closed = updated(&page.rows);

    // Then
    assert_eq!((order(&opened), order(&closed)), (SPLICED, SPLICED));
}

/// A case that declines: its name, the classes on the page (target,
/// class), the menu's class and its items' class.
type Fallback = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
    &'static str,
);

/// The insert cases that decline.
const INSERT_FALLBACKS: [Fallback; 11] = [
    ("z-index 0", &[], "flat", ""),
    ("relatively positioned", &[], "relative", ""),
    ("negative z-index", &[], "below", ""),
    ("fixed", &[], "fixed", ""),
    ("scrolling", &[], "scrolling", ""),
    ("a positioned item", &[], "", "positioned"),
    (
        "containing block not its parent",
        &[("anchor", "static")],
        "",
        "",
    ),
    (
        "a scroll container on the path",
        &[("bar", "scroller")],
        "",
        "",
    ),
    (
        "a stacking context on the path",
        &[("bar", "context")],
        "",
        "",
    ),
    (
        "an equal z-index later in the tree",
        &[("3", "equal")],
        "",
        "",
    ),
    ("a higher z-index", &[("3", "higher")], "", ""),
];

#[test]
fn a_stacked_insert_outside_the_menu_case_is_declined_and_walked() {
    for (case, classes, menu_class, item_class) in INSERT_FALLBACKS {
        // Given
        let page = menu_page(8, classes);

        // When
        page.open(menu_class, item_class);
        let counts = updated(&page.rows);

        // Then
        assert_eq!(
            (order(&counts), counts.splice_decline),
            (DECLINED_WALK, Some(SpliceDecline::InsertedStacked)),
            "{case}"
        );
        matches_full(&page.rows, case);
    }
}

/// The removal cases that decline.
const REMOVAL_FALLBACKS: [Fallback; 5] = [
    (
        "a stacking context on the path",
        &[("bar", "context")],
        "",
        "",
    ),
    ("relatively positioned", &[], "relative", ""),
    ("fixed", &[], "fixed", ""),
    ("scrolling", &[], "scrolling", ""),
    (
        "a scroll container on the path",
        &[("bar", "scroller")],
        "",
        "",
    ),
];

#[test]
fn a_menu_with_z_index_auto_and_no_positioned_sibling_after_it_is_spliced_after_its_anchor() {
    // Given
    let page = menu_page(8, &[]);

    // When: the anchor's only other child is its in-flow button, so the
    // menu goes after the anchor's frame (`order_splice_previous.rs`)
    page.open("auto", "");
    let counts = updated(&page.rows);

    // Then
    assert_eq!((order(&counts), counts.splice_decline), (SPLICED, None));
    matches_full(&page.rows, "z-index auto menu opened");
}

#[test]
fn a_menu_with_z_index_auto_or_positioned_items_is_taken_out_by_place() {
    for (case, menu_class, item_class) in [
        ("z-index auto", "auto", ""),
        ("a positioned item", "", "positioned"),
    ] {
        // Given
        let (page, menu) = opened(&[], menu_class, item_class);

        // When
        page.close(menu);
        let counts = updated(&page.rows);

        // Then: each freed step is taken out where it lies; no thumb follows one
        assert_eq!(order(&counts), SPLICED, "{case}");
        matches_full(&page.rows, case);
    }
}

#[test]
fn a_stacked_removal_outside_the_menu_case_is_declined_and_walked() {
    for (case, classes, menu_class, item_class) in REMOVAL_FALLBACKS {
        // Given
        let (page, menu) = opened(classes, menu_class, item_class);

        // When
        page.close(menu);
        let counts = updated(&page.rows);

        // Then
        assert_eq!(
            (order(&counts), counts.splice_decline),
            (DECLINED_WALK, Some(SpliceDecline::FreedStacked)),
            "{case}"
        );
        matches_full(&page.rows, case);
    }
}

#[test]
fn an_unstacked_box_is_still_spliced() {
    // Given: the menu with no position, a plain box under the anchor
    let page = menu_page(8, &[]);
    page.rows
        .doc
        .borrow_mut()
        .add_stylesheet(
            "plain.css",
            ".menu.plain { position: static; z-index: auto; }",
        )
        .expect("parses");
    updated(&page.rows);

    // When
    page.open("plain", "");
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
}
