//! The record-aware debug check (E559 P2 slice 7): after an update, a
//! record whose members are not the root's descendant elements with
//! regions off, or a member entry no record holds, panics, naming the
//! fix. Each case plants the fault, then runs the check.

use std::rc::Rc;

use vapors_dom::Dom;

use crate::layout::lane_page::VIEWPORT;
use crate::layout::region::edits_tests::page;

#[test]
#[should_panic(expected = "members are not its descendant elements")]
fn a_record_missing_a_member_fails_the_check() {
    // Given
    let (mut doc, text, _) = page(true, true);

    // When
    Rc::make_mut(&mut doc.boxes.regions).drop_last_member(text);
    doc.check_regions_against_fresh(VIEWPORT);
}

#[test]
#[should_panic(expected = "a member entry is left for a member no record holds")]
fn a_stray_member_entry_fails_the_check() {
    // Given
    let (mut doc, text, _) = page(true, true);
    let stray = doc.create_element("div");

    // When
    Rc::make_mut(&mut doc.boxes.regions).add_stray_entry(stray, text);
    doc.check_regions_against_fresh(VIEWPORT);
}

#[test]
fn an_updated_page_passes_the_check() {
    // Given
    let (mut doc, _, _) = page(true, true);

    // When / Then: no panic
    doc.check_regions_against_fresh(VIEWPORT);
}

#[test]
#[should_panic(expected = "was laid out with no record")]
fn a_region_box_without_a_record_fails_the_layout_check() {
    // Given
    let (mut doc, text, _) = page(true, true);

    // When
    Rc::make_mut(&mut doc.boxes.regions).drop_record(text);
    doc.boxes.assert_regions_recorded(&doc.boxes.placed);
}
