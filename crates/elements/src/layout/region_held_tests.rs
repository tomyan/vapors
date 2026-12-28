//! A record formed once and held while its root moves: each rebuild asks
//! the shared framing rule again where the root now is, so moved down to
//! where a lane frames or declines its children it falls back, and moved
//! within the depth, or back, its rects are today's.

use vapors_dom::{Dom, NodeId as DomNode};

use super::compose_tests::{assert_held_composed_as_ordinary, held_of};
use super::lanes_tests::{lanes_page, spaced};
use super::{Refused, RegionPlace, RegionRecord};
use crate::document::Document;
use crate::layout::BoxRect;
use crate::layout::lane_page::VIEWPORT;
use crate::layout::lane_page::element;

/// Where a failure here points, and how to rerun it.
const FIX: &str = "see crates/elements/src/layout/region_framing.rs; reproduce: cargo nextest run -p vapors-elements layout::region";

/// The top spacer given class `top`, the document updated.
fn move_to(doc: &mut Document, spacer: DomNode, top: &str) {
    doc.set_attribute(spacer, "class", top);
    doc.update(VIEWPORT).expect("updates");
}

/// Today's rects of `record`'s members.
fn todays(doc: &Document, record: &RegionRecord) -> Vec<BoxRect> {
    let painted = doc.painted().expect("painted");
    let rect = |node| *painted.rects.get(&node).expect("a rect");
    record.members.iter().map(|m| rect(m.node)).collect()
}

/// Points down the root's rows, wherever it is.
fn row_points(doc: &Document, root: DomNode) -> Vec<[f32; 2]> {
    let top = doc
        .painted()
        .expect("painted")
        .border_box(root)
        .expect("a box")
        .y;
    (0..70_u16)
        .map(|y| [50.0, top - 5.0 + f32::from(y)])
        .collect()
}

#[test]
fn a_held_record_moved_to_where_a_lane_frames_falls_back_and_moved_back_rebuilds_todays() {
    // Given: a record formed with the host at 100 px
    let (mut doc, [spacer, root, host], _) = spaced("shallow", 3);
    let record = doc.region_record(root).expect("a region");

    // When: moved to 65,496 px, where the host's lane frames its rows
    move_to(&mut doc, spacer, "at");

    // Then
    assert_eq!(
        doc.region_rects(&record),
        Err(Refused::Framable(host)),
        "{FIX}"
    );
    let held = held_of(&doc, root, record.clone());
    assert_held_composed_as_ordinary(&doc, &held, &row_points(&doc, root), "moved to the depth");

    // When: moved back up to 200 px
    move_to(&mut doc, spacer, "back");

    // Then
    assert_eq!(
        doc.region_rects(&record),
        Ok(todays(&doc, &record)),
        "{FIX}"
    );
}

#[test]
fn a_held_record_moved_within_the_depth_either_way_rebuilds_todays_rects() {
    for (formed, moved) in [("shallow", "under"), ("under", "shallow")] {
        // Given
        let (mut doc, [spacer, root, _], _) = spaced(formed, 3);
        let record = doc.region_record(root).expect("a region");

        // When
        move_to(&mut doc, spacer, moved);

        // Then
        assert_eq!(
            doc.region_rects(&record),
            Ok(todays(&doc, &record)),
            "{formed} to {moved}; {FIX}"
        );
        let held = held_of(&doc, root, record);
        assert_held_composed_as_ordinary(&doc, &held, &row_points(&doc, root), moved);
    }
}

#[test]
fn a_held_record_moved_to_a_fractional_origin_past_the_depth_falls_back() {
    // Given: formed at a fractional origin within the depth
    let (mut doc, [spacer, root, host], _) = spaced("shallow-half", 3);
    let record = doc.region_record(root).expect("a region");

    // When: moved to 65,496.5 px, where the host's lane declines frames
    move_to(&mut doc, spacer, "at-half");

    // Then
    assert_eq!(
        doc.region_rects(&record),
        Err(Refused::Framable(host)),
        "{FIX}"
    );
    let held = held_of(&doc, root, record);
    assert_held_composed_as_ordinary(&doc, &held, &row_points(&doc, root), "fractional");
}

#[test]
fn a_held_record_whose_roots_own_lane_reaches_the_depth_falls_back_naming_the_root() {
    // Given: rows directly under the root, its lane's last child 40 px
    // down it, the record formed at 100 px
    let mut built = None;
    let mut doc = lanes_page(|doc, body| {
        let spacer = element(doc, body, "shallow", None);
        let root = element(doc, body, "root", None);
        for _ in 0..3 {
            element(doc, root, "row", Some("r"));
        }
        built = Some((spacer, root));
    });
    let (spacer, root) = built.expect("built");
    let record = doc.region_record(root).expect("a region");

    // When: moved to 65,496 px, where the root's lane frames its rows
    move_to(&mut doc, spacer, "at");

    // Then
    assert_eq!(
        doc.region_rects(&record),
        Err(Refused::Framable(root)),
        "{FIX}"
    );
}

#[test]
fn local_hit_refuses_to_answer_for_a_held_record_moved_to_where_a_lane_frames() {
    // Given: a record formed at 100 px, then moved to 65,496 px
    let (mut doc, [spacer, root, host], _) = spaced("shallow", 3);
    let record = doc.region_record(root).expect("a region");
    move_to(&mut doc, spacer, "at");
    let painted = doc.painted().expect("painted");
    let scale = painted.scale;
    let (identity, always) = (|rect| rect, |_| true);
    let frames_children = |slot, origin| doc.lane_frames_children(slot, origin, scale);
    let place = RegionPlace {
        root: *painted.rects.get(&root).expect("a rect"),
        clip: None,
        on_page: &identity,
        rounded_holds: &always,
        frames_children: &frames_children,
        radii: &|_| [0.0; 4],
        uncut_on_page: &identity,
    };

    // When
    let hit = record.local_hit(row_points(&doc, root)[10], &place);

    // Then: the caller falls back rather than answer from rects the
    // record no longer places
    assert_eq!(hit, Err(Refused::Framable(host)), "{FIX}");
}
