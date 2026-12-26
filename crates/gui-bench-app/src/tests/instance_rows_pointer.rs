//! A node-free row's descendants take the pointer as their nodes do
//! (E712 R3, E716 review T5, T6): a hit, the cursor and an event's
//! target name the descendant at the place the control's node holds in
//! `elements()`, and hover leaves the same scene.
use super::instance_rows_node_free::scene_of;
use crate::app::{Mounted, mount_with};
use crate::headless::refresh;
use std::cell::RefCell;
use std::rc::Rc;
use vapors_dom::{Dom, Event, NodeId};
use vapors_elements::{Document, Point};

const ROWS: usize = 4;
const FIX: &str = "see crates/elements/src/layout/region_nested.rs (members named by reserved id); reproduce: cargo nextest run -p vapors-gui-bench-app --features e712-node-free instance_rows_pointer";

fn both() -> (Mounted, Mounted) {
    let (node_free, control) = (crate::app::mount_node_free(ROWS), mount_with(ROWS, false));
    refresh(&node_free);
    refresh(&control);
    (node_free, control)
}

/// The centre of each element of the control's first row.
fn first_row_centres(control: &Mounted) -> Vec<Point> {
    let doc = control.document.borrow();
    let painted = doc.painted().expect("painted");
    let row = crate::headless::by_class(&doc, "order-row")[0];
    let mut under = vec![row];
    let mut at = 0;
    while at < under.len() {
        under.extend(
            doc.children(under[at])
                .into_iter()
                .filter(|&c| doc.tag(c).is_some()),
        );
        at += 1;
    }
    let rects = under.iter().filter_map(|&node| painted.border_box(node));
    rects
        .map(|r| [r.x + r.width / 2.0, r.y + r.height / 2.0])
        .collect()
}

/// `node`'s place in `elements()`.
fn place(doc: &Document, node: Option<NodeId>) -> Option<usize> {
    node.map(|node| {
        doc.elements()
            .iter()
            .position(|&at| at == node)
            .expect("hit an element")
    })
}

#[test]
fn a_hit_and_the_cursor_name_the_descendant_the_controls_node_holds() {
    // Given
    let (node_free, control) = both();

    for point in first_row_centres(&control) {
        // When
        let (ours, theirs) = (node_free.document.borrow(), control.document.borrow());

        // Then
        assert_eq!(
            place(&ours, ours.hit(point)),
            place(&theirs, theirs.hit(point)),
            "hit at {point:?}\n{FIX}"
        );
        assert_eq!(
            ours.cursor(point),
            theirs.cursor(point),
            "cursor at {point:?}\n{FIX}"
        );
    }
}

/// Where a click at `point` heard on `body` found its target.
fn clicked_target(mounted: &Mounted, point: Point) -> Option<usize> {
    let heard = Rc::new(RefCell::new(None));
    let body = mounted.document.borrow().body();
    let into = Rc::clone(&heard);
    mounted.document.borrow_mut().listen(
        body,
        "click",
        Box::new(move |event: &mut Event| *into.borrow_mut() = event.target()),
    );
    crate::headless::click(mounted, point);
    let target = *heard.borrow();
    place(&mounted.document.borrow(), target)
}

#[test]
fn a_click_on_a_descendant_is_targeted_at_it_and_bubbles() {
    // Given
    let point = crate::headless::centre_of(&both().1, "pill", 0);
    let (node_free, control) = both();

    // When
    let (ours, theirs) = (
        clicked_target(&node_free, point),
        clicked_target(&control, point),
    );

    // Then
    assert!(ours.is_some(), "the click reached no listener\n{FIX}");
    assert_eq!(ours, theirs, "{FIX}");
}

#[test]
fn hovering_a_descendant_leaves_the_scene_the_control_leaves() {
    // Given
    let (node_free, control) = both();
    let point = crate::headless::centre_of(&control, "pill", 0);

    // When
    for mounted in [&node_free, &control] {
        Document::pointer_moved(&mounted.document, point);
        refresh(mounted);
    }

    // Then
    assert_eq!(scene_of(&node_free), scene_of(&control), "{FIX}");
}
