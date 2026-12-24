//! A region's hits keep exact parity with today's at a member edge whose
//! position does not survive an offset round trip from the root in f32,
//! on the edge and the representable points either side, as laid out,
//! after the region moves, and scrolled.

use vapors_dom::{Dom, NodeId as DomNode};

use super::compose_tests::{CSS as COMPOSE_CSS, assert_points_composed_as_ordinary};
use crate::document::Document;
use crate::layout::lane_page::{VIEWPORT, element, page};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region::exact";

/// Under body's 8 px margin, the root's top at 43.81328582763672; the
/// member placed two levels down, by gaps of 25.403099060058594 and
/// 103.93170166015625, so its top, 173.14808654785156, is
/// 173.14810180664062 after an offset round trip from the root; moved,
/// 7.5 px lower, it again does not round trip.
const CSS: &str = ".top { height: 35.81328582763672px } .moved { height: 43.31328582763672px } \
    .gap { height: 25.403099060058594px } .inner-gap { height: 103.93170166015625px } \
    .tall { height: 20px } .rest { height: 20px } \
    .scroll { overflow: auto; height: 300px; width: 260px } .room { height: 900px }";

/// `div.top, div.root > (div.gap, div.host > (div.inner-gap, div.tall),
/// div.rest)` in a holder of class `holder`: the document, the root, the
/// tall member and the top spacer.
fn edge_page(holder: &str) -> (Document, DomNode, DomNode, DomNode) {
    let mut built = None;
    let doc = page(&format!("{COMPOSE_CSS} {CSS}"), |doc, body| {
        let held = element(doc, body, holder, None);
        let top = element(doc, held, "top", None);
        let root = element(doc, held, "root", None);
        element(doc, root, "gap", None);
        let host = element(doc, root, "host", None);
        element(doc, host, "inner-gap", None);
        let tall = element(doc, host, "tall", Some("t"));
        element(doc, root, "rest", Some("r"));
        element(doc, held, "room", None);
        built = Some((root, tall, top));
    });
    let (root, tall, top) = built.expect("built");
    (doc, root, tall, top)
}

/// The tall member's top edge on the page and the points either side, at
/// its middle; asserts the edge does not survive the offset round trip.
fn top_edge_points(doc: &Document, root: DomNode, tall: DomNode) -> Vec<[f32; 2]> {
    let painted = doc.painted().expect("painted");
    let (r, m) = (
        painted.border_box(root).expect("a box"),
        painted.border_box(tall).expect("a box"),
    );
    let edge = m.y;
    assert_ne!(
        (edge - r.y) + r.y,
        edge,
        "root {} and edge {edge} round trip exactly: pick values that do not; {FIX}",
        r.y
    );
    let x = m.x + m.width / 2.0;
    [edge.next_down(), edge, edge.next_up()]
        .map(|y| [x, y])
        .to_vec()
}

#[test]
fn the_hit_keeps_exact_parity_at_a_divergent_member_edge() {
    // Given
    let (doc, root, tall, _) = edge_page("plain");

    // When / Then
    let points = top_edge_points(&doc, root, tall);
    assert_points_composed_as_ordinary(&doc, root, &points, "laid out");
}

#[test]
fn the_hit_keeps_exact_parity_at_a_divergent_member_edge_after_the_region_moves() {
    // Given: the region pushed 7.5 px down
    let (mut doc, root, tall, top) = edge_page("plain");
    doc.set_attribute(top, "class", "moved");
    doc.update(VIEWPORT).expect("updates");

    // When / Then
    let points = top_edge_points(&doc, root, tall);
    assert_points_composed_as_ordinary(&doc, root, &points, "moved");
}

#[test]
fn the_hit_keeps_exact_parity_at_a_divergent_member_edge_scrolled() {
    // Given: the region in a scroller scrolled 13.3 px
    let (mut doc, root, tall, _) = edge_page("scroll");
    let holder = doc.parent(root).expect("a holder");
    assert!(
        doc.scroll_to(holder, [0.0, 13.3]),
        "the holder scrolls; {FIX}"
    );
    doc.update(VIEWPORT).expect("updates");

    // When / Then: the edge as painted, scrolled
    let painted = doc.painted().expect("painted");
    let m = painted.border_box(tall).expect("a box");
    let edge = m.y;
    let points = [edge.next_down(), edge, edge.next_up()].map(|y| [m.x + m.width / 2.0, y]);
    assert_points_composed_as_ordinary(&doc, root, &points, "scrolled");
}
