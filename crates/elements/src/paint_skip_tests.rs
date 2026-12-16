//! Which boxes a paint leaves unpainted, and each way a row comes near
//! and has them painted.

use vapors_dom::{Dom, NodeId};

use crate::MAX_CLIP_CHAIN;
use crate::paint_skip_page::{Page, element, painted_page, shown};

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
fn rows_whose_list_stops_framing_them_are_painted() {
    // Given
    let mut page = shown("row");

    // When: an out-of-flow child, for which the layout makes no lane
    element(&mut page.doc, page.card, "aside");
    page.painted();

    // Then
    assert_eq!(page.doc.update_counts().lanes_framed, 0);
    assert_eq!(page.unpainted(), 0);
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
fn an_unpainted_box_changed_again_and_again_is_listed_once() {
    // Given
    let mut page = shown("row");

    // When
    for at in 0..10 {
        let class = ["row edited", "row"][at % 2];
        page.doc.set_attribute(page.shown[40], "class", class);
        page.painted();
    }

    // Then
    let longest = page.last().unpainted.values().map(Vec::len).max();
    assert_eq!(longest, Some(3), "a row's box, cell and text");
}

#[test]
fn unpainted_rows_taken_out_leave_nothing_and_show_again() {
    // Given
    let mut page = shown("row");
    for _ in 0..3 {
        // When
        for node in std::mem::take(&mut page.shown) {
            page.doc.remove(node);
        }
        page.painted();

        // Then
        assert!(page.last().unpainted.is_empty());

        // When
        page.insert("row");
        page.painted();

        // Then
        assert!(page.unpainted() > SHOWN_BOXES - 20);
    }
}

#[test]
fn a_painted_row_far_away_whose_text_changes_is_painted_again() {
    // Given
    let mut page = shown("row");
    let before = page.unpainted();

    // When
    let label = label_of(&page, page.kept[150]);
    page.doc.set_text(label, "another row");
    let painted = page.painted();

    // Then
    assert!(painted > 0);
    assert_eq!(page.unpainted(), before);
}

#[test]
fn a_far_row_whose_clip_chain_is_too_long_is_refused_when_it_is_shown() {
    // Given: rows at the limit, so one link more is refused
    let nests = (0..MAX_CLIP_CHAIN)
        .find(|&nests| painted_page(nests).last().longest_clip_chain() == MAX_CLIP_CHAIN)
        .expect("a page at the limit");
    let mut page = painted_page(nests);

    // When
    page.insert("row");
    let cut = element(&mut page.doc, page.shown[40], "cut");
    element(&mut page.doc, cut, "cell");
    let refusal = page.refusal();

    // Then
    let links = format!("{} links", MAX_CLIP_CHAIN + 1);
    let refusal = refusal.expect("refused at the show, far from the view");
    assert!(refusal.contains(&links), "{refusal}");
}

fn label_of(page: &Page, row: NodeId) -> NodeId {
    let cell = page.doc.children(row)[0];
    page.doc.children(cell)[0]
}
