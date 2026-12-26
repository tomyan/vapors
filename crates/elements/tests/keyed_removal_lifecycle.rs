//! Removing rows from a keyed `{for}` runs each removed row's cleanup
//! once, inside the edit; ends the removed rows' effects and keeps the
//! kept rows'; and drops focus only when the focused element leaves.

use crate::support;

use std::collections::HashMap;

use support::keyed_rows::page;
use support::narrow_list::VIEW;
use support::oracle::assert_matches_full;
use vapors_dom::NodeId;
use vapors_elements::Document;
use vapors_signals::Owner;

#[test]
fn each_removed_rows_cleanup_runs_once_inside_the_edit() {
    // Given
    let owner = Owner::new();
    owner.set();
    let page = page((0..6).collect());

    // When
    page.items.set(vec![0, 3, 5]);

    // Then: before any update, once each, and no kept row's
    assert_eq!(page.logged(), vec!["cleanup 1", "cleanup 2", "cleanup 4"]);
}

#[test]
fn removed_rows_effects_end_and_kept_rows_effects_still_run() {
    // Given
    let owner = Owner::new();
    owner.set();
    let page = page((0..4).collect());
    page.items.set(vec![1, 3]);
    page.logged();

    // When
    page.tick.set(7);

    // Then
    assert_eq!(page.logged(), vec!["effect 1 7", "effect 3 7"]);
}

#[test]
fn removing_the_row_holding_focus_drops_focus_and_removing_others_keeps_it() {
    // Given: the field in row 3 focused, which the list's :focus-within shows
    let owner = Owner::new();
    owner.set();
    let page = page((0..5).collect());
    let by_key: HashMap<u32, NodeId> = page.rows().into_iter().collect();
    let field = page.field(by_key[&3]);
    let unfocused = page.top(by_key[&0]);
    Document::focus(&page.doc, Some(field));
    assert_eq!(
        page.top(by_key[&0]),
        unfocused + 10.0,
        "premise: :focus-within applies"
    );

    // When: other rows go
    page.items.set(vec![0, 3, 4]);

    // Then
    assert_eq!(page.doc.borrow().active_element(), Some(field));

    // When: its row goes
    page.items.set(vec![0, 4]);

    // Then: no focus, and the list's :focus-within cleared
    assert_eq!(page.doc.borrow().active_element(), None);
    assert_eq!(page.top(by_key[&0]), unfocused);
    assert_matches_full(&page.doc, VIEW(), "removing the focused row");
}
