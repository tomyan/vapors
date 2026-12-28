use super::*;
use crate::headless::by_class;
use crate::microbench_rename::LONG_NAME;

const ORDERS: usize = 80;

/// The name text of the order row at `at(rows)`.
fn name_text(mounted: &Mounted, at: impl Fn(usize) -> usize) -> NodeId {
    let doc = mounted.document.borrow();
    let names = by_class(&doc, "order-name");
    let name = names[at(names.len())];
    doc.children(name)[0]
}

fn name_of(mounted: &Mounted, text: NodeId) -> String {
    let doc = mounted.document.borrow();
    doc.text(text).expect("a text").to_owned()
}

#[test]
fn the_renamed_scenario_is_prepared_with_the_middle_rows_name_text() {
    // Given, When
    let prepared = Scenario::Renamed.prepare(ORDERS);

    // Then
    let middle = name_text(&prepared.mounted, |rows| rows / 2);
    assert!(matches!(prepared.update, Update::Rename(text) if text == middle));
}

#[test]
fn the_renamed_update_gives_the_middle_row_the_long_name() {
    // Given
    let prepared = Scenario::Renamed.prepare(ORDERS);
    let middle = name_text(&prepared.mounted, |rows| rows / 2);

    // When
    let (_, mounted) = prepared.act_kept();

    // Then
    assert_eq!(name_of(&mounted, middle), LONG_NAME);
}

#[test]
fn the_renamed_update_writes_to_the_text_it_was_prepared_with_and_searches_for_no_other() {
    // Given: an update prepared with the first row's name, not the middle's
    let mounted = with_rows(ORDERS);
    let first = name_text(&mounted, |_| 0);
    let middle = name_text(&mounted, |rows| rows / 2);
    let prepared = Prepared {
        update: Update::Rename(first),
        mounted,
    };

    // When
    let (_, mounted) = prepared.act_kept();

    // Then
    assert_eq!(name_of(&mounted, first), LONG_NAME);
    assert_ne!(name_of(&mounted, middle), LONG_NAME);
}

#[test]
fn the_search_finds_the_text_the_renamed_scenario_is_prepared_with() {
    // Given
    let prepared = Scenario::Renamed.prepare(ORDERS);

    // When
    let found = Search::prepare(ORDERS).act();

    // Then
    assert!(matches!(prepared.update, Update::Rename(text) if text == found));
}
