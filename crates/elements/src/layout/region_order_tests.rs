//! E569 cases 1 and 2: a positioned member with `z-index: auto` keeps
//! the subtree on ordinary boxes, which paint it in the enclosing
//! context's layers, and the pointer over a member names that member,
//! not the root.

use vapors_dom::NodeId as DomNode;

use super::Refused;
use super::compose_tests::composed_hit;
use crate::document::Document;
use crate::layout::Content;
use crate::layout::lane_page::{element, page};
use crate::paint_order::{Step, paint_steps_and_top};
use crate::stacking::Stackings;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

const CSS: &str = ".root { width: 200px } .row { height: 20px } \
    .lift { position: relative; top: 10px; height: 20px } .inner { height: 8px }";

/// `body > (div.root > (div.row "a", div.lift > div.inner, div.row "b"),
/// div.row "next")`: the root, the lifted member and the root's next
/// sibling.
fn layered_page() -> (Document, [DomNode; 3]) {
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        element(doc, root, "row", Some("a"));
        let lift = element(doc, root, "lift", None);
        element(doc, lift, "inner", None);
        element(doc, root, "row", Some("b"));
        let next = element(doc, body, "row", Some("next"));
        built = Some([root, lift, next]);
    });
    (doc, built.expect("built"))
}

/// `div.root > (div.row "a", div.row > div.inner, div.row "b")`: the
/// root and its members in tree order.
fn plain_page() -> (Document, DomNode, Vec<DomNode>) {
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        let a = element(doc, root, "row", Some("a"));
        let host = element(doc, root, "row", None);
        let inner = element(doc, host, "inner", None);
        let b = element(doc, root, "row", Some("b"));
        built = Some((root, vec![a, host, inner, b]));
    });
    let (root, members) = built.expect("built");
    (doc, root, members)
}

/// The order today's boxes paint `members` in.
fn todays_order(doc: &Document, members: &[DomNode]) -> Vec<DomNode> {
    let boxes = &doc.boxes.placed.boxes;
    let used = &doc.kept.as_ref().expect("updated").used;
    let stackings = Stackings::of(boxes, used);
    let (steps, _) = paint_steps_and_top(boxes, &|slot| stackings.get(slot));
    let element = |step: &Step| match (step, &boxes[step.index()].content) {
        (Step::Box(_), Content::Element(node)) if members.contains(node) => Some(*node),
        _ => None,
    };
    steps.iter().filter_map(element).collect()
}

#[test]
fn a_positioned_member_with_auto_z_index_keeps_the_subtree_on_ordinary_boxes() {
    // Given
    let (doc, [root, lift, _]) = layered_page();

    // When / Then: refused, naming the member and the reason
    assert_eq!(doc.region_record(root), Err(Refused::Layer(lift)), "{FIX}");
}

#[test]
fn the_ordinary_boxes_paint_the_lifted_member_after_the_roots_next_sibling() {
    // Given: the subtree a record refuses, on ordinary boxes
    let (doc, nodes) = layered_page();

    // When
    let order = todays_order(&doc, &nodes);

    // Then: the lift paints in the enclosing context's layers, after
    // the root's next sibling, which a record painted at the root's
    // step could not keep
    let [root, lift, next] = nodes;
    assert_eq!(order, vec![root, next, lift], "{FIX}");
}

#[test]
fn the_pointer_over_a_member_names_the_member_todays_hit_names() {
    // Given: points at each member's centre
    let (doc, root, members) = plain_page();
    let painted = doc.painted().expect("painted");
    let points: Vec<[f32; 2]> = members
        .iter()
        .map(|&m| painted.border_box(m).expect("a box"))
        .map(|r| [r.x + r.width / 2.0, r.y + r.height / 2.0])
        .collect();

    for (i, point) in points.into_iter().enumerate() {
        // When
        let hit = composed_hit(&doc, root, point);

        // Then: the member at its centre, as today, not the root
        let named = members[i];
        assert_eq!(hit, Some(named), "at {point:?}; {FIX}");
        assert_eq!(
            painted.hit(point),
            Some(named),
            "today's hit at {point:?}; {FIX}"
        );
    }
}

#[test]
fn the_pointer_passes_through_a_member_that_takes_no_pointer() {
    // Given: div.root > (div.row "a", div.ghost "b"): the ghost has
    // pointer-events none
    let mut built = None;
    let css = format!("{CSS} .ghost {{ pointer-events: none; height: 20px }}");
    let doc = page(&css, |doc, body| {
        let root = element(doc, body, "root", None);
        element(doc, root, "row", Some("a"));
        let ghost = element(doc, root, "ghost", Some("b"));
        built = Some((root, ghost));
    });
    let (root, ghost) = built.expect("built");
    let painted = doc.painted().expect("painted");
    let at = painted.border_box(ghost).expect("a box");
    let point = [at.x + at.width / 2.0, at.y + at.height / 2.0];

    // When
    let hit = composed_hit(&doc, root, point);

    // Then: the root, not the ghost, as today's hit
    assert_eq!(hit, Some(root), "{FIX}");
    assert_eq!(painted.hit(point), Some(root), "today's hit; {FIX}");
}
