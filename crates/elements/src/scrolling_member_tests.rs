//! A wheel over a region member: a member has no box of its own, so a
//! scroll over it goes where a scroll over its root goes, the nearest
//! scroll container around the root that can move, as with regions off.
//! The member stays the element hit, so a click or hover over it reaches
//! it as before.

use vapors_dom::Dom;

use super::member_page::{FIX, both, pages, pill_centre, target, target_over};

#[test]
fn a_wheel_over_a_region_member_scrolls_its_nearest_scroll_container() {
    // Given
    let pages = pages();

    // When
    let [off, on] = pages.each_ref().map(|page| target(page, [0.0, 40.0]));

    // Then
    assert_eq!(off, "list", "regions off: the list takes the wheel; {FIX}");
    assert_eq!(on, off, "regions on: as off; {FIX}");
}

#[test]
fn a_wheel_over_a_region_member_moves_the_list_as_with_regions_off() {
    // Given
    let mut pages = pages();

    // When
    let moved = pages.each_mut().map(|page| {
        let at = pill_centre(page);
        let moved = page.doc.scroll_by(at, [0.0, 40.0]);
        (moved, page.doc.scroll_offset(page.list))
    });

    // Then
    assert_eq!(moved[0], (true, Some([0.0, 40.0])), "regions off; {FIX}");
    assert_eq!(moved[1], moved[0], "regions on: as off; {FIX}");
}

#[test]
fn a_wheel_over_a_member_of_a_list_at_its_end_passes_to_the_outer_container() {
    // Given: the list scrolled to its end, the outer container at its
    // top; the last row's pill is in view
    let mut pages = pages();
    both(&mut pages, |page| {
        assert!(
            page.doc.scroll_to(page.list, [0.0, 1.0e6]),
            "the list scrolls; {FIX}"
        );
    });

    // When
    let down = pages
        .each_ref()
        .map(|page| target_over(page, page.last, [0.0, 40.0]));
    let up = pages
        .each_ref()
        .map(|page| target_over(page, page.last, [0.0, -40.0]));

    // Then: down passes out to the outer container; up the list takes
    assert_eq!(down, ["outer", "outer"], "down at the list's end; {FIX}");
    assert_eq!(up, ["list", "list"], "up at the list's end; {FIX}");
}

#[test]
fn a_wheel_over_a_member_where_no_container_can_move_goes_nowhere() {
    // Given: the list and the outer container each at their top
    let pages = pages();

    // When
    let up = pages.each_ref().map(|page| target(page, [0.0, -40.0]));
    let sideways = pages.each_ref().map(|page| target(page, [40.0, 0.0]));

    // Then
    assert_eq!(up, ["none", "none"], "up at both tops; {FIX}");
    assert_eq!(
        sideways,
        ["none", "none"],
        "across, where nothing overflows; {FIX}"
    );
}

#[test]
fn a_click_or_hover_over_a_region_member_still_hits_the_member() {
    // Given
    let pages = pages();

    // When
    let hits = pages.each_ref().map(|page| {
        let painted = page.doc.painted().expect("painted");
        let at = pill_centre(page);
        (painted.hit(at) == Some(page.pill), painted.cursor(at))
    });

    // Then: the pill is the element hit and shows its own cursor, both ways
    assert!(hits[0].0, "regions off: the pill is hit; {FIX}");
    assert_eq!(hits[1], hits[0], "regions on: as off; {FIX}");
}

#[test]
fn bringing_a_region_member_into_view_scrolls_its_list_as_with_regions_off() {
    // Given: the last row's pill below the list's view
    let mut pages = pages();

    // When
    let scrolled = pages.each_mut().map(|page| {
        let bounds = page.doc.painted().expect("painted").border_box(page.last);
        let bounds = bounds.expect("the last pill has a border box");
        let moved = page.doc.scroll_into_view(page.last, bounds);
        (
            moved,
            page.doc.scroll_offset(page.list),
            page.doc.scroll_offset(page.outer),
        )
    });

    // Then
    assert!(scrolled[0].0, "regions off: the list moves; {FIX}");
    assert_eq!(scrolled[1], scrolled[0], "regions on: as off; {FIX}");
}

#[test]
fn a_wheel_over_a_square_text_member_scrolls_its_nearest_scroll_container() {
    // Given: the number cell, a region of one text span, as the bench
    // order row's number and amount cells are
    let pages = pages();

    // When
    let targets = pages
        .each_ref()
        .map(|page| target_over(page, page.number, [0.0, 40.0]));

    // Then
    assert_eq!(targets, ["list", "list"], "a wheel over the number; {FIX}");
}

#[test]
fn a_wheel_over_a_member_removed_since_the_last_update_answers_as_painted() {
    // Given: where a wheel over the first row's pill goes, then the row
    // removed, not yet updated
    let mut pages = pages();
    let before = pages.each_ref().map(|page| target(page, [0.0, 40.0]));
    let at = pages.each_ref().map(pill_centre);
    for page in &mut pages {
        page.doc.remove(page.row);
    }

    // When
    let after = [0, 1].map(|i| {
        let page = &pages[i];
        let hit = page.doc.painted().expect("painted").hit(at[i]);
        (
            hit == Some(page.pill),
            page.doc.scroll_target(at[i], [0.0, 40.0]) == Some(page.list),
        )
    });

    // Then: the painted scene answers, the pill hit and the list chosen
    assert_eq!(before, ["list", "list"], "before the removal; {FIX}");
    assert_eq!(
        after,
        [(true, true), (true, true)],
        "after it, before an update; {FIX}"
    );
}
