//! The regions a paint reads members through (E559 P2 slice 6, E600-S6b):
//! after an edit lays a region out again, a member's border box is read
//! from the new record, not the one the last paint shared; the shared
//! regions are never copied, as the last paint releases them before
//! layout (E600-S6c).

use vapors_dom::{Dom, NodeId as DomNode};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "the paint must hold the kept regions as they are after keep_regions (update_paint.rs, \
    layout/region_held.rs); reproduce: cargo nextest run -p vapors-elements layout::region::snapshot";

const CSS: &str = "body { margin: 0 } .card { width: 200px } .line { height: 10px } \
    .tall { height: 30px } .aside { height: 5px }";

/// `body > (div.card > div.text > (div.line "one", div.line "two"),
/// div.aside)`, regions `on`, the text block hinted: the document and
/// the lines, then the aside.
fn page(on: bool) -> (Document, [DomNode; 3]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", None);
    doc.arena
        .get_mut(text, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    let one = element(&mut doc, text, "line", Some("one"));
    let two = element(&mut doc, text, "line", Some("two"));
    let aside = element(&mut doc, body, "aside", None);
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !on;
    doc.update(VIEWPORT).expect("updates");
    (doc, [one, two, aside])
}

/// The second line's border box.
fn second(doc: &Document, nodes: [DomNode; 3]) -> Option<crate::layout::BoxRect> {
    doc.painted().expect("painted").border_box(nodes[1])
}

#[test]
fn a_member_is_read_from_the_record_its_last_layout_kept() {
    // Given
    let (mut off, nodes) = page(false);
    let (mut on, _) = page(true);
    assert_eq!(
        second(&on, nodes),
        second(&off, nodes),
        "before the edit; {FIX}"
    );

    // When: the first line grows, so the region is laid out again
    for doc in [&mut off, &mut on] {
        doc.set_attribute(nodes[0], "class", "line tall");
        doc.update(VIEWPORT).expect("updates");
    }

    // Then
    let moved = second(&off, nodes).expect("a box");
    assert_eq!(moved.y, 30.0, "the second line moved down");
    assert_eq!(second(&on, nodes), Some(moved), "after the edit; {FIX}");
    assert_eq!(
        on.boxes.region_counts.snapshot_clones, 0,
        "not copied: the last paint released them before layout; {FIX}"
    );
}

#[test]
fn the_regions_are_not_copied_when_no_region_changes() {
    // Given
    let (mut on, nodes) = page(true);

    // When: only the aside, outside the region, changes
    on.set_attribute(nodes[2], "class", "aside tall");
    on.update(VIEWPORT).expect("updates");

    // Then
    assert_eq!(on.boxes.region_counts.snapshot_clones, 0, "{FIX}");
    assert!(
        second(&on, nodes).is_some(),
        "the member is still read; {FIX}"
    );
}
