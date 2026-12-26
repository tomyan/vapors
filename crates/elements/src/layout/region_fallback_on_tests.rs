//! Regions on, eligibility lost and found (E559 P2 slice 7): an edit that
//! makes a member one the guard refuses (rounded) returns the subtree to
//! boxes: its record and member entries go and its members have boxes;
//! undoing the edit lays it out as a region again. The page is as with
//! regions off at each step.

use vapors_dom::{Dom, NodeId as DomNode};

use crate::document::Document;
use crate::layout::region::edits_tests::{Edit, FIX, edited};
use crate::layout::region::parity::{assert_as_off, boxes};

fn round(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.set_attribute(lines[1], "class", "line round");
}

fn unround(doc: &mut Document, _: DomNode, lines: &[DomNode]) {
    doc.set_attribute(lines[1], "class", "line");
}

#[test]
fn a_member_made_ineligible_returns_the_subtree_to_boxes() {
    for lanes in [false, true] {
        // Given: the region stands before the edit
        let [_, (before, text)] = edited(lanes, &[]);
        assert!(before.boxes.regions.record(text).is_some(), "{FIX}");

        // When
        let [(off, _), (on, text)] = edited(lanes, &[round as Edit]);

        // Then
        assert!(
            on.boxes.regions.record(text).is_none(),
            "the region is gone; {FIX}"
        );
        assert_eq!(
            on.boxes.region_roots_held(),
            0,
            "no member entry is left; {FIX}"
        );
        assert_eq!(
            boxes(&on),
            boxes(&off),
            "every member has its box again; {FIX}"
        );
        assert_as_off(&off, &on, &format!("lanes {lanes}; {FIX}"));
    }
}

#[test]
fn undoing_it_lays_the_subtree_out_as_a_region_again() {
    for lanes in [false, true] {
        // Given / When
        let [(off, _), (on, text)] = edited(lanes, &[round as Edit, unround]);

        // Then
        let record = on
            .boxes
            .regions
            .record(text)
            .expect("the region stands again");
        assert_eq!(record.members.len(), 4, "{FIX}");
        assert_eq!(on.boxes.region_roots_held(), 4, "{FIX}");
        assert_as_off(&off, &on, &format!("lanes {lanes}; {FIX}"));
    }
}
