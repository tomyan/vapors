//! Regions on, paint (E559 P2 slice 5): the page's items, first drawn
//! first with their clips, are the items it draws with regions off: each
//! member's background and border and each run's text, in the same order
//! and places, under the same clips; a text run compared by its string.

use vapors_dom::NodeId as DomNode;
use vapors_scene::{Item, TextId};
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region_paint.rs (P2 slice 5); reproduce: cargo nextest run -p vapors-elements layout::region::paint_on";

const CSS: &str = "body { margin: 0 } .card { width: 200px; padding: 3px; background-color: #eee; border-radius: 6px } \
    .text { padding: 2px 4px; background-color: #ddd } \
    .line { height: 10.5px; margin: 1px 6px; border-top: 1px solid #333; background-color: #fafafa; color: #123 } \
    .hide { visibility: hidden }";

/// The page laid out with regions `on`, lanes `lanes`: `div.card >
/// div.text > ("lead", div.line "one", div.line.hide "two", div.line
/// "three")`, the text block hinted as a region root.
fn page(on: bool, lanes: bool) -> (Document, DomNode) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    let card = element(&mut doc, body, "card", None);
    let text = element(&mut doc, card, "text", Some("lead"));
    doc.arena
        .get_mut(text, "hint")
        .element_mut()
        .expect("an element")
        .region_hint = true;
    for (class, words) in [("line", "one"), ("line hide", "two"), ("line", "three")] {
        element(&mut doc, text, class, Some(words));
    }
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !on;
    doc.boxes.lanes_off = !lanes;
    doc.update(VIEWPORT).expect("updates");
    (doc, text)
}

/// Each item drawn, first first, with its clip; a text run's id, which
/// each document issues, replaced by its string.
fn drawn(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let items = painted.scene().items().map(|(mut item, clip)| {
        let mut string = String::new();
        if let Item::Text { text, .. } = &mut item {
            painted.text(*text).text().clone_into(&mut string);
            *text = TextId(0);
        }
        format!("{item:?} {string:?} {clip:?}")
    });
    items.collect()
}

#[test]
fn every_item_is_drawn_as_with_regions_off() {
    for lanes in [false, true] {
        // Given
        let (off, _) = page(false, lanes);
        let (on, text) = page(true, lanes);
        assert!(
            on.region_member_rects(text).is_some(),
            "the region stands; {FIX}"
        );

        // Then
        let (want, got) = (drawn(&off), drawn(&on));
        assert!(
            want.iter().any(|item| item.contains("\"three\"")),
            "the page draws its text: {want:?}"
        );
        assert_eq!(got, want, "lanes {lanes}; {FIX}");
    }
}
