//! A change at or under a region member is a change to its root: the
//! root's box is built again and its record dropped, so the next layout
//! evaluates the region afresh (E606-R18, slice 6a).

use crate::document::Document;
use crate::layout::region::edits_tests::{Edit, FIX, edited, heighten, recolour, retext};
use crate::layout::region::parity::assert_as_off;
use vapors_dom::{Dom, NodeId as DomNode};

#[test]
fn a_members_text_colour_or_height_edit_lays_its_region_out_afresh() {
    let edits: [(&str, Edit); 3] = [("text", retext), ("colour", recolour), ("height", heighten)];
    for lanes in [false, true] {
        for (name, edit) in edits {
            // Given / When
            let [(off, _), (on, text)] = edited(lanes, &[edit]);

            // Then
            assert!(
                on.boxes.regions.record(text).is_some(),
                "{name}: no region stands; {FIX}"
            );
            assert_as_off(&off, &on, &format!("{name}, lanes {lanes}; {FIX}"));
        }
    }
}

fn reorder(doc: &mut Document, text: DomNode, lines: &[DomNode]) {
    doc.insert_before(text, lines[3], Some(lines[0]));
}

fn take_out(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.remove(lines[2]);
}

fn put_back(doc: &mut Document, text: DomNode, lines: &[DomNode]) {
    let line = doc.create_element("div");
    doc.set_attribute(line, "class", "line");
    let words = doc.create_text("two");
    doc.append(line, words);
    doc.insert_before(text, line, Some(lines[0]));
}

#[test]
fn reordering_members_lays_the_region_out_afresh() {
    for lanes in [false, true] {
        // Given / When
        let [(off, _), (on, text)] = edited(lanes, &[reorder]);

        // Then
        assert!(
            on.boxes.regions.record(text).is_some(),
            "no region stands; {FIX}"
        );
        assert_as_off(&off, &on, &format!("lanes {lanes}; {FIX}"));
    }
}

#[test]
fn a_member_removed_then_an_equal_one_inserted_elsewhere_lays_the_region_out_afresh() {
    for lanes in [false, true] {
        // Given / When
        let [(off, _), (on, text)] = edited(lanes, &[take_out, put_back]);

        // Then
        assert!(
            on.boxes.regions.record(text).is_some(),
            "no region stands; {FIX}"
        );
        assert_as_off(&off, &on, &format!("lanes {lanes}; {FIX}"));
    }
}

#[test]
fn removing_a_region_root_forgets_its_region() {
    // Given / When
    let [(off, _), (on, text)] = edited(true, &[|doc, text, _| doc.remove(text)]);

    // Then
    assert!(
        on.boxes.regions.record(text).is_none(),
        "a removed root's region stands; {FIX}"
    );
    assert_eq!(
        on.boxes.regions.roots_held(),
        0,
        "a removed root's members are held; {FIX}"
    );
    assert_as_off(&off, &on, FIX);
}

fn member_style(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.set_attribute(lines[2], "style", "padding-left: 9px");
}

fn root_font(doc: &mut Document, text: DomNode, _: &[DomNode]) {
    doc.set_attribute(text, "style", "font-size: 20px");
}

fn parent_font(doc: &mut Document, text: DomNode, _: &[DomNode]) {
    let card = doc.parent(text).expect("the card");
    doc.set_attribute(card, "style", "font-size: 20px");
}

#[test]
fn a_style_edit_on_a_member_or_inherited_by_members_lays_the_region_out_afresh() {
    let edits: [(&str, Edit); 3] = [
        ("member style", member_style),
        ("root font", root_font),
        ("parent font", parent_font),
    ];
    for lanes in [false, true] {
        for (name, edit) in edits {
            // Given / When
            let [(off, _), (on, text)] = edited(lanes, &[edit]);

            // Then
            assert!(
                on.boxes.regions.record(text).is_some(),
                "{name}: no region stands; {FIX}"
            );
            assert_as_off(&off, &on, &format!("{name}, lanes {lanes}; {FIX}"));
        }
    }
}

fn unhint(doc: &mut Document, text: DomNode, _: &[DomNode]) {
    let element = doc.arena.get_mut(text, "hint").element_mut();
    element.expect("an element").region_hint = false;
    doc.set_attribute(text, "class", "text");
}

#[test]
fn a_root_whose_hint_is_taken_away_returns_to_boxes() {
    // Given / When
    let [(off, _), (on, text)] = edited(true, &[unhint]);

    // Then
    assert!(
        on.boxes.regions.record(text).is_none(),
        "an unhinted root's region stands; {FIX}"
    );
    assert_as_off(&off, &on, FIX);
}
