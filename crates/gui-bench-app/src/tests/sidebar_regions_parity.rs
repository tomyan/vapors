//! The dashboard sidebar's brand and user cells, which mount as compact
//! regions beside the nav's block (`ui/sidebar.wisp`), against the same
//! dashboard with instances off: the same tree, boxes, scene, hits over
//! the sidebar, accessibility snapshot and focus order, through choosing
//! a nav item, and the same document left once the dashboard is dropped.
//! Static text outside a text field takes no selection in vapors, so
//! the sidebar's only selection is the current nav item.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::NodeId;
use vapors_elements::{AxMirrorNode, Document, Modifiers};

use super::mixed_read::{boxes, identity, scene, tree};
use crate::app::{Mounted, mount_with};
use crate::headless::{by_class, centre_of, refresh};

const FIX: &str = "the sidebar's compact regions differ from its node-by-node control (compiler \
                   codegen/instance_subtree_emit.rs, elements instance_mount_compact.rs); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app sidebar_regions_parity";

const ROWS: usize = 40;

/// Points the hits are read at over the sidebar, every 6 px.
const HIT_STEP: f32 = 6.0;

fn both() -> (Mounted, Mounted) {
    let (ours, control) = (mount_with(ROWS, true), mount_with(ROWS, false));
    refresh(&ours);
    refresh(&control);
    (ours, control)
}

/// What the tests compare of one dashboard.
#[derive(Debug, PartialEq)]
struct Seen {
    tree: Vec<String>,
    boxes: Vec<Option<[f32; 4]>>,
    scene: Vec<String>,
    hits: Vec<String>,
}

fn seen(mounted: &Mounted) -> Seen {
    let doc = mounted.document.borrow();
    Seen {
        tree: tree(&doc),
        boxes: boxes(&doc),
        scene: scene(&doc),
        hits: sidebar_hits(&doc),
    }
}

/// What each point of a grid over the sidebar's border box hits.
fn sidebar_hits(doc: &Document) -> Vec<String> {
    let sidebar = by_class(doc, "sidebar")[0];
    let painted = doc.painted().expect("laid out");
    let rect = painted
        .border_box(sidebar)
        .expect("the sidebar is laid out");
    let mut answers = Vec::new();
    let mut y = rect.y + HIT_STEP / 2.0;
    while y < rect.y + rect.height {
        let mut x = rect.x + HIT_STEP / 2.0;
        while x < rect.x + rect.width {
            let answer = doc.hit([x, y]).map(|node| identity(doc, node));
            answers.push(format!("({x}, {y}): {answer:?}"));
            x += HIT_STEP;
        }
        y += HIT_STEP;
    }
    answers
}

#[test]
fn the_sidebars_regions_mount_compact_and_read_as_the_control_does() {
    // Given, When
    let (ours, control) = both();

    // Then: two more compact regions than order rows, and the same page
    let live = ours.document.borrow().compact_counts().live;
    let control_live = control.document.borrow().compact_counts().live;
    assert_eq!((live, control_live), (ROWS + 2, 0), "{FIX}");
    assert_eq!(seen(&ours), seen(&control), "{FIX}");
}

#[test]
fn choosing_a_nav_item_leaves_the_sidebar_as_the_control_leaves_it() {
    // Given
    let (ours, control) = both();

    // When: the second nav item is clicked on both
    for mounted in [&ours, &control] {
        let at = centre_of(mounted, "item", 1);
        Document::pointer_moved(&mounted.document, at);
        Document::pointer_pressed(&mounted.document, at);
        Document::pointer_released(&mounted.document, at);
        refresh(mounted);
    }

    // Then
    assert_eq!(ours.active.get(), 1, "the click chose the item\n{FIX}");
    assert_eq!(seen(&ours), seen(&control), "{FIX}");
}

#[test]
fn the_accessibility_snapshot_matches_the_controls() {
    // Given, When
    let (ours, control) = both();

    // Then
    assert_eq!(ax(&ours), ax(&control), "{FIX}");
}

/// The accessibility snapshot, each node renumbered by its place among
/// the document's elements so two documents compare.
fn ax(mounted: &Mounted) -> Vec<AxMirrorNode> {
    let doc = mounted.document.borrow();
    let elements = doc.elements();
    let place = |id: NodeId| {
        let at = elements.iter().position(|&node| node == id);
        NodeId(at.expect("a record names an element") as u64)
    };
    let records = doc.ax_mirror_snapshot().expect("a snapshot");
    let renumber = |mut record: AxMirrorNode| {
        record.node = place(record.node);
        record.parent = record.parent.map(place);
        record
    };
    records.into_iter().map(renumber).collect()
}

#[test]
fn tab_moves_focus_through_the_same_elements_as_the_control() {
    // Given
    let (ours, control) = both();

    // When, Then: each of the first eight Tabs focuses the same element
    for press in 0..8 {
        let focused: Vec<Option<String>> = [&ours, &control].map(|mounted| tab(mounted)).into();
        assert_eq!(focused[0], focused[1], "Tab {press}\n{FIX}");
    }
}

/// Presses Tab, lays out, and names the focused element.
fn tab(mounted: &Mounted) -> Option<String> {
    Document::key_pressed(&mounted.document, "Tab", Modifiers::default());
    Document::key_released(&mounted.document, "Tab", Modifiers::default());
    refresh(mounted);
    let doc = mounted.document.borrow();
    doc.active_element().map(|node| identity(&doc, node))
}

#[test]
fn dropping_the_dashboard_leaves_what_dropping_the_control_leaves() {
    // Given, When: each dashboard mounted, laid out and dropped in turn
    let ours = left_after_drop(true);
    let control = left_after_drop(false);

    // Then: the same owners and reactive nodes outlive each, and the
    // document keeps the same elements (a dropped root leaves its nodes
    // in place on both; removal of compact regions is held by
    // mixed_rows_parity's removal test)
    assert_eq!(ours.0, control.0, "owners and reactive nodes left\n{FIX}");
    assert_eq!(ours.1, control.1, "{FIX}");
}

/// The owners and reactive nodes a dashboard's drop leaves alive beyond
/// those alive before its mount, and its document's tree after the drop.
fn left_after_drop(instances: bool) -> ((isize, isize), Vec<String>) {
    let before = vapors_signals::live_counts();
    let mounted = mount_with(ROWS, instances);
    refresh(&mounted);
    let document: Rc<RefCell<Document>> = Rc::clone(&mounted.document);
    drop(mounted);
    let after = vapors_signals::live_counts();
    let delta = |now: usize, then: usize| now.cast_signed() - then.cast_signed();
    let left = (
        delta(after.owners, before.owners),
        delta(after.nodes, before.nodes),
    );
    let tree = tree(&document.borrow());
    (left, tree)
}
