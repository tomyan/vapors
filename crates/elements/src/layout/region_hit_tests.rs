//! A region's hit names the member today's hit names at every pixel of
//! the root and around it: edges, a member overlapping its sibling, one
//! overflowing the root, a hidden one, one that takes no pointer.

use vapors_dom::NodeId as DomNode;

use super::compose_tests::assert_points_composed_as_ordinary;
use crate::layout::lane_page::{element, page};

const CSS: &str = ".root { width: 200px; padding: 4px } .row { height: 20px } \
    .over { margin: -8px 0 0 20px; height: 20px; width: 60px } \
    .wide { width: 240px; height: 10px } .hidden { visibility: hidden; height: 20px } \
    .ghost { pointer-events: none; height: 20px } .inner { margin-left: 30px; width: 20px; height: 8px }";

#[test]
fn the_hit_names_todays_member_at_every_pixel_in_and_around_the_root() {
    // Given
    let mut built = None;
    let doc = page(CSS, |doc, body| {
        let root = element(doc, body, "root", None);
        let mut members = vec![element(doc, root, "row", Some("a"))];
        for class in ["over", "wide", "hidden", "ghost", "row"] {
            members.push(element(doc, root, class, Some("b")));
        }
        let host = members[3];
        members.push(element(doc, host, "inner", None));
        built = Some((root, members));
    });
    let (root, _): (DomNode, Vec<DomNode>) = built.expect("built");
    let painted = doc.painted().expect("painted");
    let origin = painted.border_box(root).expect("a box");

    // When / Then: every whole pixel from 10 px before the root to 60 px
    // past its right edge and 10 px past its bottom
    let pixels = |from: f32, past: f32| {
        (0..)
            .map(move |d: u16| from + f32::from(d))
            .take_while(move |&at| at < past)
    };
    let rows = pixels(origin.y - 10.0, origin.y + origin.height + 10.0);
    let points: Vec<[f32; 2]> = rows
        .flat_map(|y| pixels(origin.x - 10.0, origin.x + origin.width + 60.0).map(move |x| [x, y]))
        .collect();
    assert_points_composed_as_ordinary(&doc, root, &points, "every pixel");
}
