//! A top context put in or taken out in an update that also changes
//! something else (`docs/plans/splice-d-stacked.md`): beside a plain
//! box under the same owner, in place of another top context, or with a
//! second owner reshaped. Each matches a full update through the oracle,
//! and a debug build compares the spliced order with a fresh walk.

use crate::support;

use support::basics::{element, text};
use support::menu_page::menu_page;
use support::splice_page::{DECLINED_WALK, SPLICED, inserted, matches_full, order, updated};
use vapors_dom::Dom;
use vapors_elements::SpliceDecline;

#[test]
fn a_menu_and_a_plain_box_put_in_together_paint_the_plain_box_below_the_menu() {
    // Given: a second kept child of the anchor, after its button
    let page = menu_page(8, &[]);
    let second = {
        let mut doc = page.rows.doc.borrow_mut();
        let second = element(&mut doc, page.anchor, "span", "");
        text(&mut doc, second, "More");
        second
    };
    updated(&page.rows);

    // When: the menu before the second child, a plain box after it, so
    // the plain box's outlines and the menu both go at the end
    {
        let mut doc = page.rows.doc.borrow_mut();
        let menu = doc.create_element("div");
        doc.set_attribute(menu, "class", "menu");
        doc.insert_before(page.anchor, menu, Some(second));
        let item = element(&mut doc, menu, "div", "item");
        text(&mut doc, item, "CSV");
        element(&mut doc, page.anchor, "span", "");
    }
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "menu and plain box");
}

#[test]
fn a_menu_replaced_by_another_in_one_update_is_spliced() {
    // Given
    let page = menu_page(8, &[]);
    let first = page.open("", "");
    updated(&page.rows);

    // When: the open menu's z-index is freed as the new one comes in
    page.close(first);
    page.open("", "");
    let counts = updated(&page.rows);

    // Then
    assert_eq!(order(&counts), SPLICED);
    matches_full(&page.rows, "menu replaced");
}

#[test]
fn a_menu_closed_while_a_row_is_put_in_declines_for_its_stacking() {
    // Given
    let page = menu_page(8, &[]);
    let menu = page.open("", "");
    updated(&page.rows);

    // When: two owners reshaped, the anchor and the body
    page.close(menu);
    inserted(&page.rows, Some(4), "");
    let counts = updated(&page.rows);

    // Then: the freed stacking declines first, as before the narrowed splice
    assert_eq!(
        (order(&counts), counts.splice_decline),
        (DECLINED_WALK, Some(SpliceDecline::FreedStacked))
    );
    matches_full(&page.rows, "menu closed with a row put in");
}
