//! Regions on, records (E559 P2): each record the nested layout keeps is
//! the record P1 forms from the same page laid out with regions off:
//! every member's element, parent, place, size, padding and pointer
//! flags; only its slot, a nested box's, differs.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::region::Member;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region_nested.rs (the member record); reproduce: cargo nextest run -p vapors-elements layout::region::records_on";

const CSS: &str = "body { margin: 0 } .card { width: 200px; padding: 3px } \
    .text { padding: 2px 4px } .line { margin: 1px 6px; padding: 1px 2px 3px 5px } \
    .pass { pointer-events: none } .hide { visibility: hidden }";

/// `div.card > div.text > (div.line "one", div.line.pass "two",
/// div.line.hide "three")`, regions `on`, lanes `lanes`, the text block
/// hinted as a region root.
fn page(on: bool, lanes: bool) -> (Document, DomNode) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", None);
    doc.arena
        .get_mut(text, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    for (class, words) in [
        ("line", "one"),
        ("line pass", "two"),
        ("line hide", "three"),
    ] {
        element(&mut doc, text, class, Some(words));
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !on;
    doc.boxes.lanes_off = !lanes;
    doc.update(VIEWPORT).expect("updates");
    (doc, text)
}

/// `members` with each slot cleared.
fn slotless(members: &[Member]) -> Vec<Member> {
    members
        .iter()
        .map(|member| Member { slot: 0, ..*member })
        .collect()
}

#[test]
fn every_kept_record_is_the_record_formed_with_regions_off() {
    for lanes in [false, true] {
        // Given
        let (off, text) = page(false, lanes);
        let (on, _) = page(true, lanes);

        // When
        let formed = off.region_record(text).expect("the subtree forms a region");
        let kept = on.boxes.regions.record(text).expect("the region stands");

        // Then
        assert_eq!(kept.members.len(), 3, "{FIX}");
        assert_eq!(
            slotless(&kept.members),
            slotless(&formed.members),
            "lanes {lanes}; {FIX}"
        );
    }
}
