//! A region's local hits composed into the ordinary lookup answer as the
//! ordinary lookup does at every pixel: under a clipping ancestor, a
//! scrolled one, a rounded clip, and with a later sibling overlapping a
//! member, and under roots that take no pointer, are hidden or rounded.
//! The composition (`kept_hits_region.rs`) answers at the root's paint
//! label by the region's local hit, given the root's frame, rect, clip
//! and rounded clips; the ancestors' clips and the global hit order are
//! the ordinary lookup's own.

use vapors_dom::NodeId as DomNode;

use super::RegionRecord;
use crate::document::Document;
use crate::kept_hits::region::Region;
use crate::layout::lane_page::{VIEWPORT, element, page};
use crate::layout::{BoxRect, Key};
use crate::paint_labels::Label;
use crate::paint_order::Step;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region.rs and kept_hits_region.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

pub(super) const CSS: &str = ".root { width: 200px } .row { height: 20px } \
    .clip { overflow: hidden; height: 30px } .round { overflow: hidden; height: 40px; border-radius: 14px } \
    .scroller { overflow: auto; height: 30px } .next { margin-top: -15px; height: 20px; width: 120px } \
    .nohit { pointer-events: none } .unseen { visibility: hidden } .curved { border-radius: 12px } \
    .row { pointer-events: auto; visibility: visible }";

/// `body > div.<holder> > div.root > three rows`, then `div.next` under
/// body when `next`; the root and the holder.
fn held_page(holder: &str, next: bool) -> (Document, DomNode, DomNode) {
    styled_page(holder, "root", next)
}

/// As `held_page`, the root's classes `root_class`.
fn styled_page(holder: &str, root_class: &str, next: bool) -> (Document, DomNode, DomNode) {
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let held = element(doc, body, holder, None);
        let root = element(doc, held, root_class, None);
        for text in ["a", "b", "c"] {
            element(doc, root, "row", Some(text));
        }
        if next {
            element(doc, body, "next", Some("next"));
        }
        built = Some((root, held));
    });
    let (root, held) = built.expect("built");
    (doc, root, held)
}

/// What a consumer holds for `root`'s region: `record`, and from the
/// boxes the root keeps now, its paint label, frame, rect in it, the clip
/// it paints under and whether it is painted.
pub(super) struct Held {
    record: RegionRecord,
    label: Label,
    frame: usize,
    rect: BoxRect,
    clip: Option<BoxRect>,
    painted: bool,
}

/// `record`, held for `root`, with where the root is painted now.
pub(super) fn held_of(doc: &Document, root: DomNode, record: RegionRecord) -> Held {
    let painted = doc.painted().expect("painted");
    let slot = doc
        .boxes
        .placed
        .slots
        .of(Key::Element(root))
        .expect("a box");
    let order = &painted.order;
    let step = order.steps.iter().position(|&s| s == Step::Box(slot));
    let step = step.expect("the root's paint step");
    Held {
        record,
        label: order.labels[step],
        frame: order.clips.frame(slot),
        rect: *painted.rects.get(&root).expect("a rect in its frame"),
        clip: order.clips.own(slot).map(|clip| clip.rect),
        painted: !painted.unpainted.holds(slot),
    }
}

/// Every whole pixel of the viewport answers the same through the
/// composed hits as through the ordinary lookup.
fn assert_composed_as_ordinary(doc: &Document, root: DomNode, case: &str) {
    let pixels: Vec<[f32; 2]> = (0..200_u16)
        .flat_map(|y| (0..300_u16).map(move |x| [f32::from(x), f32::from(y)]))
        .collect();
    assert_points_composed_as_ordinary(doc, root, &pixels, case);
}

/// Each of `points` answers the same through the composed hits as
/// through the ordinary lookup, the record formed now.
pub(super) fn assert_points_composed_as_ordinary(
    doc: &Document,
    root: DomNode,
    points: &[[f32; 2]],
    case: &str,
) {
    let held = held_of(doc, root, doc.region_record(root).expect("a region"));
    assert_held_composed_as_ordinary(doc, &held, points, case);
}

/// Each of `points` answers the same through `held` composed in as
/// through the ordinary lookup.
pub(super) fn assert_held_composed_as_ordinary(
    doc: &Document,
    held: &Held,
    points: &[[f32; 2]],
    case: &str,
) {
    let painted = doc.painted().expect("painted");
    for &point in points {
        let composed = composed_with(doc, held, point);
        assert_eq!(composed, painted.hit(point), "{case} at {point:?}; {FIX}");
    }
}

/// The topmost element under `point` with `root`'s region, formed now,
/// composed into the ordinary lookup.
pub(super) fn composed_hit(doc: &Document, root: DomNode, point: [f32; 2]) -> Option<DomNode> {
    let held = held_of(doc, root, doc.region_record(root).expect("a region"));
    composed_with(doc, &held, point)
}

/// The topmost element under `point` with `held` composed in.
pub(super) fn composed_with(doc: &Document, held: &Held, point: [f32; 2]) -> Option<DomNode> {
    let painted = doc.painted().expect("painted");
    let scale = painted.scale;
    let frames_children = |slot, origin| doc.lane_frames_children(slot, origin, scale);
    let used = &doc.kept.as_ref().expect("updated").used;
    let radii = |node| used[&node].decoration.radii;
    let region = Region {
        record: &held.record,
        label: held.label,
        frame: held.frame,
        root: held.rect,
        clip: held.clip,
        root_painted: held.painted,
        frames_children: &frames_children,
        radii: &radii,
    };
    let rounding = |slot| painted.order.clips.rounding(slot);
    painted
        .kept_hits()
        .hit_with_region(point, &painted.frames, &rounding, &region)
}

#[test]
fn local_hits_composed_under_a_clipping_ancestor_answer_as_the_ordinary_lookup() {
    // Given: the rows overflow a 30 px ancestor that hides overflow
    let (doc, root, _) = held_page("clip", false);

    // When / Then
    assert_composed_as_ordinary(&doc, root, "clipping ancestor");
}

#[test]
fn local_hits_composed_under_a_scrolled_ancestor_answer_as_the_ordinary_lookup() {
    // Given: the ancestor scrolled 15 px down
    let (mut doc, root, scroller) = held_page("scroller", false);
    assert!(
        doc.scroll_to(scroller, [0.0, 15.0]),
        "the scroller scrolls; {FIX}"
    );
    doc.update(VIEWPORT).expect("updates");

    // When / Then
    assert_composed_as_ordinary(&doc, root, "scrolled ancestor");
}

#[test]
fn local_hits_composed_under_a_rounded_clip_answer_as_the_ordinary_lookup() {
    // Given: the rows under a 14 px rounded clip
    let (doc, root, _) = held_page("round", false);

    // When / Then
    assert_composed_as_ordinary(&doc, root, "rounded clip");
}

#[test]
fn local_hits_composed_beside_an_overlapping_later_sibling_answer_as_the_ordinary_lookup() {
    // Given: a sibling after the root's holder pulled 15 px up over the
    // last row
    let (doc, root, _) = held_page("plain", true);

    // When / Then
    assert_composed_as_ordinary(&doc, root, "overlapping later sibling");
}

#[test]
fn local_hits_composed_under_roots_without_a_hit_or_rounded_answer_as_the_ordinary_lookup() {
    for root_class in ["root nohit", "root unseen", "root curved"] {
        // Given: a root that takes no pointer, one that is hidden, and a
        // rounded one, each with members that are hit
        let (doc, root, _) = styled_page("clip", root_class, false);

        // When / Then
        assert_composed_as_ordinary(&doc, root, root_class);
    }
}

#[test]
fn local_hits_composed_under_a_hitless_root_in_a_rounded_clip_answer_as_the_ordinary_lookup() {
    // Given: a root taking no pointer under an ancestor that rounds its clip
    let (doc, root, _) = styled_page("round", "root nohit", false);

    // When / Then
    assert_composed_as_ordinary(&doc, root, "hitless root, rounded clip");
}
