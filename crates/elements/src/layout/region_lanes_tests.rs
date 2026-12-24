//! A region with lanes on: the starts lanes write are added back into its
//! members' locations, so its rects and hits match today's; and the
//! shared framing rule's boundaries (`lane.rs`): a lane of 31 children
//! keeps a record and one of 32 refuses it, as does a lane whose children
//! reach 65,536 px down its frame, framed at a whole origin and declined
//! at a fractional one. A root left unpainted far from the view has its
//! hits answered by the ordinary lookup. The rule is asked at a box's
//! top in its frame, not on the page: a row framed in its lane deep in a
//! scroller keeps a record, and a scrolled deep root is judged where its
//! frame has it.

use vapors_dom::NodeId as DomNode;
use vapors_text::FontSystem;

use super::Refused;
use super::compose_tests::assert_points_composed_as_ordinary;
use crate::document::Document;
use crate::layout::Key;
use crate::layout::lane_page::{VIEWPORT, element};

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region_framing.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

pub(super) const CSS: &str = "body { margin: 0 } .root { width: 200px } .row { height: 20px } \
    .shallow { height: 100px } .shallow-half { height: 100.5px } .under { height: 65495px } \
    .at { height: 65496px } .at-half { height: 65496.5px } .back { height: 200px } \
    .deep { height: 70000px } .cell { height: 20px } \
    .scroll { overflow: auto; height: 200px; width: 260px }";

/// A page styled by `CSS`, built under body by `build`, laid out once
/// with lanes on.
pub(super) fn lanes_page(build: impl FnOnce(&mut Document, DomNode)) -> Document {
    let mut doc = Document::new(FontSystem::bundle_only());
    let body = doc.body();
    build(&mut doc, body);
    doc.add_stylesheet("page.css", CSS).expect("parses");
    doc.update(VIEWPORT).expect("updates");
    doc
}

/// `div.<top>, div.root > div.host > rows` of `rows` rows under body:
/// the document, the top spacer, the root, the host and the rows. The
/// host's lane's last child starts 20 * (rows - 1) px down it.
pub(super) fn spaced(top: &str, rows: usize) -> (Document, [DomNode; 3], Vec<DomNode>) {
    let mut built = None;
    let doc = lanes_page(|doc, body| {
        let spacer = element(doc, body, top, None);
        let root = element(doc, body, "root", None);
        let host = element(doc, root, "host", None);
        let rows: Vec<DomNode> = (0..rows)
            .map(|_| element(doc, host, "row", Some("r")))
            .collect();
        built = Some(([spacer, root, host], rows));
    });
    let (nodes, rows) = built.expect("built");
    (doc, nodes, rows)
}

/// The slot of `node`'s box.
fn slot(doc: &Document, node: DomNode) -> usize {
    doc.boxes
        .placed
        .slots
        .of(Key::Element(node))
        .expect("a box")
}

#[test]
fn starts_written_by_lanes_are_added_back_so_rects_and_hits_match_todays() {
    // Given: lanes on, three rows in the host's lane
    let (doc, [_, root, host], rows) = spaced("shallow", 3);
    let lanes = doc.boxes.placed.lanes.borrow();
    let lane = lanes.lane(slot(&doc, host)).expect("the host has a lane");
    let (third, layout) = (
        slot(&doc, rows[2]),
        &doc.boxes.placed.boxes[slot(&doc, rows[2])].layout,
    );
    assert_eq!(
        lane.written_start(third),
        Some(40.0),
        "the lane wrote the third row's start; {FIX}"
    );
    assert_ne!(
        layout.location.y,
        lanes.taffy_location(third, layout).y,
        "the start must matter; {FIX}"
    );
    drop(lanes);

    // When
    let record = doc.region_record(root).expect("a region");

    // Then
    assert_eq!(doc.rects_check(&record), Ok(()), "{FIX}");
    let points: Vec<[f32; 2]> = (90..180_u16).map(|y| [50.0, f32::from(y)]).collect();
    assert_points_composed_as_ordinary(&doc, root, &points, "lanes on");
}

#[test]
fn a_lane_of_31_children_keeps_a_record_and_one_of_32_refuses_it() {
    // Given / When
    let (few, [_, few_root, _], _) = spaced("shallow", 31);
    let (many, [_, many_root, _], many_rows) = spaced("shallow", 32);

    // Then: 32 children are framed (FRAMED_CHILDREN)
    assert!(few.region_record(few_root).is_ok(), "31 children; {FIX}");
    assert_eq!(
        many.region_record(many_root),
        Err(Refused::Framed(many_rows[0])),
        "{FIX}"
    );
}

#[test]
fn a_lane_reaching_65536_px_refuses_a_record_just_under_it_keeps_one() {
    // Given / When: the host's last row starts 40 px down it, the host at
    // 65,495 px (its last start at 65,535) and 65,496 px (at 65,536)
    let (under, [_, under_root, _], _) = spaced("under", 3);
    let (at, [_, at_root, _], at_rows) = spaced("at", 3);

    // Then: at the depth the lane frames its children (FRAMED_DEPTH)
    assert!(
        under.region_record(under_root).is_ok(),
        "just under the depth; {FIX}"
    );
    assert_eq!(
        at.region_record(at_root),
        Err(Refused::Framed(at_rows[0])),
        "{FIX}"
    );
}

#[test]
fn a_lane_declining_frames_at_a_fractional_origin_refuses_a_record() {
    // Given: the host at 65,496.5 px, its children past the depth but its
    // origin not a whole pixel, so the lane declines frames and its
    // children stay in the root's frame
    let (doc, [_, root, host], rows) = spaced("at-half", 3);
    let painted = doc.painted().expect("painted");
    assert_eq!(
        painted.node_frames.get(&rows[0]),
        painted.node_frames.get(&root),
        "{FIX}"
    );

    // When / Then
    assert_eq!(
        doc.region_record(root),
        Err(Refused::Framable(host)),
        "{FIX}"
    );
}

#[test]
fn a_root_left_unpainted_far_from_the_view_answers_as_the_ordinary_lookup() {
    // Given: 50 rows 200 px tall put in among 200 painted rows of a
    // scrolled list (`paint_skip_page.rs`); the 41st put in is far from
    // the view and left unpainted
    let page = crate::paint_skip_page::shown("tall");
    let (doc, root) = (&page.doc, page.shown[40]);
    let painted = doc.painted().expect("painted");
    assert!(
        painted.unpainted.holds(slot(doc, root)),
        "the row is left unpainted; {FIX}"
    );
    let top = painted.border_box(root).expect("a box").y;

    // When / Then: down the row and the 100 px of the list's view
    let down = |y: u16| [50.0, f32::from(y)];
    let mut points: Vec<[f32; 2]> = (0..100_u16).map(down).collect();
    points.extend((0..200_u16).map(|y| [50.0, top + f32::from(y)]));
    assert_points_composed_as_ordinary(doc, root, &points, "unpainted root");
}

#[test]
fn a_painted_root_framed_in_its_lane_deep_in_a_scroller_keeps_a_record() {
    // Given: a scroller scrolled 70,000 px down to a list of 40 rows (a
    // lane that frames them), each row holding three cells; row 2 in view
    let mut built = None;
    let mut doc = lanes_page(|doc, body| {
        let scroller = element(doc, body, "scroll", None);
        element(doc, scroller, "deep", None);
        let list = element(doc, scroller, "list", None);
        let rows: Vec<DomNode> = (0..40).map(|_| element(doc, list, "root", None)).collect();
        for &row in &rows {
            for _ in 0..3 {
                element(doc, row, "cell", Some("c"));
            }
        }
        built = Some((scroller, list, rows[2]));
    });
    let (scroller, list, root) = built.expect("built");
    assert!(doc.scroll_to(scroller, [0.0, 70_000.0]), "scrolls");
    doc.update(VIEWPORT).expect("updates");
    let painted = doc.painted().expect("painted");
    assert_ne!(
        painted.node_frames.get(&root),
        painted.node_frames.get(&list),
        "row framed; {FIX}"
    );
    assert!(
        !painted.unpainted.holds(slot(&doc, root)),
        "row painted; {FIX}"
    );

    // When
    let record = doc.region_record(root);

    // Then: its lane is asked at its top in its own frame, not 70,040 px
    assert_eq!(record.as_ref().map(|r| r.members.len()), Ok(3), "{FIX}");
    let points: Vec<[f32; 2]> = (0..200_u16).map(|y| [50.0, f32::from(y)]).collect();
    assert_points_composed_as_ordinary(&doc, root, &points, "framed row deep in a scroller");
}

#[test]
fn a_deep_root_in_a_scrolled_scroller_is_judged_at_its_top_in_the_scroll_frame() {
    for (top, formed) in [("under", true), ("at-half", false)] {
        // Given: root > host > three rows, the host 65,495 px or 65,496.5 px
        // down a scroller scrolled to show it near the page's top
        let mut built = None;
        let mut doc = lanes_page(|doc, body| {
            let scroller = element(doc, body, "scroll", None);
            element(doc, scroller, top, None);
            let root = element(doc, scroller, "root", None);
            let host = element(doc, root, "host", None);
            for _ in 0..3 {
                element(doc, host, "row", Some("r"));
            }
            built = Some((scroller, root, host));
        });
        let (scroller, root, host) = built.expect("built");
        assert!(doc.scroll_to(scroller, [0.0, 65_450.0]), "scrolls");
        doc.update(VIEWPORT).expect("updates");

        // When
        let record = doc.region_record(root);

        // Then: at 65,496.5 px in its frame the host's lane declines
        // frames, though the root is 46 px down the page
        if formed {
            assert!(record.is_ok(), "{top}: {record:?}; {FIX}");
            let points: Vec<[f32; 2]> = (0..200_u16).map(|y| [50.0, f32::from(y)]).collect();
            assert_points_composed_as_ordinary(&doc, root, &points, top);
        } else {
            assert_eq!(record, Err(Refused::Framable(host)), "{top}; {FIX}");
        }
    }
}
