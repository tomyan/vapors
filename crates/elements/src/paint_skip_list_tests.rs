//! What is listed of the boxes left unpainted, and for how long.

use vapors_dom::Dom;

use crate::paint_skip_page::{element, shown};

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
    let longest = page.last().unpainted.longest_row();
    assert_eq!(longest, 3, "a row's box, cell and text");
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
    assert!(page.last().unpainted.is_empty());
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
        assert!(page.unpainted() > 130);
    }
}

#[test]
#[should_panic(expected = "which holds no kept paint")]
fn a_box_with_no_part_that_was_not_left_unpainted_is_refused_by_the_scene() {
    // Given: a painted row's box whose part is lost
    let mut page = shown("row");
    let painted = page.doc.painted.as_mut().expect("updated");
    let slot = painted.kept_boxes.iter().rposition(Option::is_some);
    painted.kept_boxes[slot.expect("a part")] = None;

    // When
    page.last().scene().labelled_parts().count();
}
