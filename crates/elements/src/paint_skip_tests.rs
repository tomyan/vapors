//! Which boxes a paint leaves unpainted, and each way a row comes near
//! and has them painted.

use vapors_dom::Dom;

use crate::paint_skip_page::{painted_page, shown};

/// The boxes of the 50 rows shown.
const SHOWN_BOXES: usize = 150;

#[test]
fn shown_rows_far_from_the_view_are_not_painted_and_are_still_visible() {
    // When
    let page = shown("row");

    // Then
    let counts = page.doc.update_counts();
    assert!(counts.boxes_painted < 20, "{counts:?}");
    assert!(page.unpainted() > SHOWN_BOXES - 20, "{}", page.unpainted());
    let last = *page.shown.last().expect("rows");
    assert!(page.last().is_visible(last));
    assert!(page.last().border_box(last).is_some());
}

#[test]
fn an_unpainted_row_hidden_is_not_visible_until_it_is_shown_again() {
    // Given
    let mut page = shown("row");
    let row = page.shown[40];

    // When
    page.doc.set_attribute(row, "class", "row hidden");
    let painted = page.painted();

    // Then
    assert_eq!(painted, 0);
    assert!(!page.last().is_visible(row));

    // When
    page.doc.set_attribute(row, "class", "row");
    page.painted();

    // Then
    assert!(page.last().is_visible(row));
}

#[test]
fn unpainted_texts_keep_their_layouts_so_a_scroll_to_them_shapes_nothing() {
    // Given: far more texts left unpainted than painted
    let mut page = painted_page(0);
    page.append_labelled(2000);
    page.painted();
    assert!(page.unpainted() > 5000, "{}", page.unpainted());

    // When: updates that ask for none of them, then a scroll to some
    for y in [1.0, 2.0, 3.0] {
        page.scroll_to_row(y);
        page.painted();
    }
    page.scroll_to_row(1500.0);
    let painted = page.painted();

    // Then
    assert!(painted > 6, "{painted}");
    assert_eq!(page.doc.text_layouts_built(), 0);
}

#[test]
fn the_first_paint_leaves_no_box_unpainted() {
    assert_eq!(painted_page(0).unpainted(), 0);
}

#[test]
fn a_scroll_paints_the_rows_it_brings_near() {
    // Given
    let mut page = shown("row");
    let before = page.unpainted();

    // When
    page.scroll_to_row(100.0);
    let painted = page.painted();

    // Then
    assert!((3..=12).contains(&painted), "{painted}");
    assert_eq!(page.unpainted(), before - painted);
}

#[test]
fn a_row_scrolled_to_takes_the_pointer() {
    // Given: 79 rows painted first and 19 shown are above it
    let mut page = shown("row");
    let row = page.shown[19];

    // When
    page.scroll_to_row(98.0);
    page.painted();

    // Then
    let hit = page.last().hit([150.0, 20.0]).expect("a row");
    assert!(hit == row || page.doc.parent(hit) == Some(row), "{hit:?}");
}

#[test]
fn rows_removed_above_bring_unpainted_rows_near_with_no_scroll() {
    // Given
    let mut page = shown("row");
    let before = page.unpainted();

    // When
    for node in &page.kept[0..80] {
        page.doc.remove(*node);
    }
    let painted = page.painted();

    // Then
    assert!(painted > 6, "{painted}");
    assert!(page.unpainted() < before);
}

#[test]
fn a_taller_list_brings_rows_near() {
    // Given
    let mut page = shown("row");
    let before = page.unpainted();

    // When
    page.doc.set_attribute(page.list, "class", "list tall");
    page.painted();

    // Then
    assert!(page.unpainted() < before);
}

#[test]
fn an_unpainted_row_restyled_stays_unpainted_until_it_is_near() {
    // Given
    let mut page = shown("row");
    page.doc
        .set_attribute(page.shown[19], "class", "row edited");
    let restyled = page.painted();

    // When
    page.scroll_to_row(98.0);
    let near = page.painted();

    // Then: its colour is held to a fresh paint's by the debug check
    assert_eq!(restyled, 0);
    assert!(near >= 3, "{near}");
}

#[test]
fn a_painted_row_far_away_whose_text_changes_is_painted_again() {
    // Given
    let mut page = shown("row");
    let before = page.unpainted();

    // When
    let label = page.label_of(page.kept[150]);
    page.doc.set_text(label, "another row");
    let painted = page.painted();

    // Then
    assert!(painted > 0);
    assert_eq!(page.unpainted(), before);
}
