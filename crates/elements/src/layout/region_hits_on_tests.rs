//! Regions on, hits (E559 P2 slice 4): the production hit names, at
//! every pixel of the page, the element it names with regions off: a
//! member over its root, the root between its members, the page around
//! them, a member nested in a member over its parent, a member that
//! takes no pointer passed through, and a later
//! ordinary sibling that overlaps a member above it.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region_paint.rs (P2 slice 4); reproduce: cargo nextest run -p vapors-elements layout::region::hits_on";

const CSS: &str = "body { margin: 0 } .card { width: 200px; padding: 3px } \
    .text { padding: 2px 4px } .line { height: 10.5px; margin: 1px 6px } \
    .pass { pointer-events: none } .mark { height: 4px; width: 20px; margin: -16px 0 0 30px } /* inside its line */ \
    .lift { position: relative; top: -14px; height: 8px; margin-left: 40px; width: 30px }";

/// The page laid out with regions `on`, lanes `lanes`: `div.card >
/// (div.text > (div.line ("one", div.mark), div.line.pass "two", div.line "three"),
/// div.lift)`, the text block hinted as a region root.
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
    let classed = [("line", "one"), ("line pass", "two"), ("line", "three")];
    let first = classed.map(|(class, words)| element(&mut doc, text, class, Some(words)))[0];
    element(&mut doc, first, "mark", None);
    element(&mut doc, card, "lift", None);
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.boxes.regions_off = !on;
    doc.boxes.lanes_off = !lanes;
    doc.update(VIEWPORT).expect("updates");
    (doc, text)
}

#[test]
fn every_pixel_hits_what_it_hits_with_regions_off() {
    for lanes in [false, true] {
        // Given
        let (off, _) = page(false, lanes);
        let (on, text) = page(true, lanes);
        assert!(
            on.region_member_rects(text).is_some(),
            "the region stands; {FIX}"
        );

        // When / Then: each pixel's centre, and each pixel's corner
        let (off, on) = (
            off.painted().expect("painted"),
            on.painted().expect("painted"),
        );
        for y in (0..60u8).map(f32::from) {
            for x in (0..220u8).map(f32::from) {
                for at in [[x, y], [x + 0.5, y + 0.5]] {
                    assert_eq!(on.hit(at), off.hit(at), "at {at:?}, lanes {lanes}; {FIX}");
                }
            }
        }
    }
}
