//! The ink read of several slots (`damage.rs` `read_ink`): a slot in the
//! frame of the slot before it is read against that frame's answer, and
//! a slot in another frame asks again.

use vapors_dom::{Dom, NodeId};
use vapors_scene::Rect;
use vapors_text::FontSystem;

use super::{LOOKUPS, Scenes, read_ink};
use crate::document::Document;
use crate::painted::Painted;
use crate::update::Viewport;

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};

/// Two scroll containers of three painted boxes each, the first
/// scrolled 10px and the second 25px, so a box's ink on the page
/// depends on which frame it is read in; each container's boxes.
fn page() -> (Document, [[NodeId; 3]; 2]) {
    let mut doc = Document::new(FontSystem::bundle_only());
    let css = "body { margin: 0; } .scroller { overflow: auto; height: 40px; } \
        .item { height: 30px; background-color: red; }";
    doc.add_stylesheet("app.css", css).expect("parses");
    let body = doc.body();
    let scrollers = [10.0, 25.0].map(|offset| {
        let scroller = doc.create_element("div");
        doc.set_attribute(scroller, "class", "scroller");
        doc.append(body, scroller);
        let items = [(); 3].map(|()| {
            let item = doc.create_element("div");
            doc.set_attribute(item, "class", "item");
            doc.append(scroller, item);
            item
        });
        (scroller, offset, items)
    });
    doc.update(VIEWPORT).expect("updates");
    for (scroller, offset, _) in scrollers {
        assert!(doc.scroll_to(scroller, [0.0, offset]), "scrolls");
    }
    (doc, scrollers.map(|(_, _, items)| items))
}

/// The slot whose kept paint holds `node`'s hit.
fn slot_of(painted: &Painted, node: NodeId) -> usize {
    let holds = |kept: &Option<crate::kept_box::KeptBox>| {
        let hits = kept.iter().flat_map(|kept| kept.own.hits.iter());
        hits.clone().any(|&(hit, _)| hit == node)
    };
    painted.kept_boxes.iter().position(holds).expect("painted")
}

/// The ink of `nodes`' boxes read in one call, and the frames it asked
/// for.
fn ink(painted: &Painted, nodes: &[NodeId]) -> (Vec<Rect>, usize) {
    let slots: Vec<(usize, Scenes)> = nodes
        .iter()
        .map(|&node| (slot_of(painted, node), Scenes::Whole))
        .collect();
    let (mut rects, before) = (Vec::new(), LOOKUPS.with(std::cell::Cell::get));
    assert!(read_ink(painted, &slots, &mut rects), "every frame is held");
    (rects, LOOKUPS.with(std::cell::Cell::get) - before)
}

#[test]
fn boxes_in_one_frame_share_one_lookup() {
    // Given
    let (mut doc, [first, _]) = page();
    let painted = doc.update(VIEWPORT).expect("updates");

    // When
    let (rects, lookups) = ink(painted, &first);

    // Then: the third box is scrolled out of its container and has no
    // ink; it is read all the same
    assert_eq!(rects.len(), 2);
    assert_eq!(lookups, 1);
}

#[test]
fn a_box_in_another_frame_is_read_in_its_own_frame() {
    // Given: boxes of the two containers, alternating: a frame boundary
    // after each
    let (mut doc, [first, second]) = page();
    let painted = doc.update(VIEWPORT).expect("updates");
    let nodes = [first[0], second[0], first[1], second[1]];

    // When: read together, and each alone
    let (together, lookups) = ink(painted, &nodes);
    let alone: Vec<Rect> = nodes
        .iter()
        .flat_map(|&node| ink(painted, &[node]).0)
        .collect();

    // Then: the same ink, and a lookup at every boundary
    assert_eq!(together, alone);
    assert_eq!(lookups, 4);
}
