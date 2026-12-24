//! Regions on (E559 P2 slice 3): an eligible subtree's members have no
//! boxes of their own, element or text run, and their rects, laid out by
//! the region evaluator, are the rects the same page has with regions
//! off, lanes on and off. A subtree the guard refuses keeps its boxes. A
//! member's root is known while its region stands and forgotten when the
//! subtree returns to boxes.

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};
use crate::layout::layout_box::Content;
use crate::layout::{BoxRect, Key};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs (P2 slice 3); reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = "body { margin: 0 } .card { width: 200px; border-radius: 8px; padding: 3px } \
    .text { padding: 2px } .line { height: 10.25px } .round { border-radius: 2px }";

/// `div.card > div.text > (div.line "one", div.line "two")` laid out with
/// regions `on` and lanes `lanes`, the text block hinted as a region root
/// (as the compiler hints one) and the first line's class `line` plus
/// `extra`: the document, the text block and the lines.
fn card(on: bool, lanes: bool, extra: &str) -> (Document, DomNode, [DomNode; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", None);
    hint(&mut doc, text);
    let one = element(&mut doc, text, &format!("line {extra}"), Some("one"));
    let two = element(&mut doc, text, "line", Some("two"));
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !on;
    doc.boxes.lanes_off = !lanes;
    doc.update(VIEWPORT).expect("updates");
    (doc, text, [one, two])
}

/// Hints `node` as a region root, as generated code does.
fn hint(doc: &mut Document, node: DomNode) {
    let element = doc
        .arena
        .get_mut(node, "hint")
        .element_mut()
        .expect("an element");
    element.region_hint = true;
}

/// The boxes laid out: every slot not vacant.
fn boxes(doc: &Document) -> usize {
    let placed = &doc.boxes.placed.boxes;
    placed
        .iter()
        .filter(|b| !matches!(b.content, Content::Vacant))
        .count()
}

/// The boxes under `node`'s box, not counting its own.
fn boxes_under(doc: &Document, node: DomNode) -> usize {
    let placed = &doc.boxes.placed;
    let slot = placed.slots.of(Key::Element(node)).expect("a box");
    let mut stack = placed.boxes[slot].children.clone();
    let mut count = 0;
    while let Some(at) = stack.pop() {
        count += 1;
        stack.extend(placed.boxes[at].children.iter().copied());
    }
    count
}

#[test]
fn a_regions_members_have_no_boxes_element_or_text_run() {
    // Given: the same page with regions off and on
    let (off, off_text, _) = card(false, true, "");
    let (on, on_text, lines) = card(true, true, "");

    // Then: every box under the text block is gone, the block keeps its own
    let removed = boxes_under(&off, off_text);
    assert_eq!(removed, 4, "two lines and their text runs; {FIX}");
    assert_eq!(boxes(&off) - boxes(&on), removed, "{FIX}");
    let slots = &on.boxes.placed.slots;
    assert!(slots.of(Key::Element(on_text)).is_some(), "{FIX}");
    assert!(
        lines
            .iter()
            .all(|&line| slots.of(Key::Element(line)).is_none()),
        "{FIX}"
    );
}

#[test]
fn a_regions_member_rects_are_its_rects_with_regions_off() {
    for lanes in [false, true] {
        // Given
        let (off, _, off_lines) = card(false, lanes, "");
        let (on, on_text, on_lines) = card(true, lanes, "");

        // When
        let rects = on.region_member_rects(on_text).expect("a region");

        // Then
        let painted = off.painted().expect("painted");
        let today: Vec<BoxRect> = off_lines
            .iter()
            .map(|n| *painted.rects.get(n).expect("a rect"))
            .collect();
        let nodes: Vec<DomNode> = rects.iter().map(|&(node, _)| node).collect();
        assert_eq!(nodes, on_lines.to_vec(), "lanes {lanes}; {FIX}");
        let got: Vec<BoxRect> = rects.iter().map(|&(_, rect)| rect).collect();
        assert_eq!(got, today, "lanes {lanes}; {FIX}");
    }
}

#[test]
fn a_subtree_the_guard_refuses_keeps_its_boxes_with_regions_on() {
    // Given: a line rounded, so no region forms in the text block
    let (off, _, _) = card(false, true, "round");
    crate::layout::region::build::take_refused();
    let (on, on_text, _) = card(true, true, "round");

    // Then
    assert_eq!(boxes(&on), boxes(&off), "{FIX}");
    assert_eq!(on.region_member_rects(on_text), None, "{FIX}");
    let line = on.children(on_text)[0];
    let refused = crate::layout::region::build::take_refused();
    let expected = (on_text, Some(super::Refused::Rounded(line)));
    assert!(
        refused.contains(&expected),
        "the refusal is noted with its reason: {refused:?}; {FIX}"
    );
}

#[test]
fn a_members_root_is_known_while_its_region_stands_and_forgotten_after() {
    // Given: a region
    let (mut doc, text, lines) = card(true, true, "");
    assert_eq!(doc.boxes.region_root_of(lines[0]), Some(text), "{FIX}");

    // When: a line rounded, so the block returns to boxes
    doc.set_attribute(lines[0], "class", "line round");
    doc.update(VIEWPORT).expect("updates");

    // Then: no stale entry is left
    assert!(
        lines
            .iter()
            .all(|&line| doc.boxes.region_root_of(line).is_none()),
        "{FIX}"
    );
    assert_eq!(doc.boxes.region_roots_held(), 0, "{FIX}");
}
