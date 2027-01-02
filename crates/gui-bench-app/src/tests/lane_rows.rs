//! Literal rows each holding an element in a block list (the shape of
//! the corpus's `lane_list_paint` fixture) against the same page with
//! instances off: each row mounts compact, the list stays node by node,
//! and its lane frames the rows as the control's does, so the page lays
//! out and paints the same before and after a row is inserted
//! (`instance_subtrees.rs` `crowded`). An ignored measurement counts
//! the work of the same steps at 40 and 400 rows.
use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::Dom;
use vapors_elements::{Document, Viewport};

use super::hole_mount::document;
use super::hole_pages::lane_rows40::{LaneRows40, LaneRows40Props};
use super::hole_pages::lane_rows400::{LaneRows400, LaneRows400Props};
use super::mixed_read::{boxes, scene, tree};
use crate::headless::by_class;

const FIX: &str = "a list of literal rows lost its lane or its layout (compiler codegen/instance_subtrees.rs \
                   `crowded`, elements layout/region_build.rs `Refused::Framable`); reproduce: \
                   cargo nextest run -p vapors-gui-bench-app lane_rows";

const VIEW: Viewport = Viewport {
    width: 640.0,
    height: 400.0,
    scale: 1.0,
};

/// What a page shows: the lanes framed, its tree, boxes and scene.
type Seen = (usize, Vec<String>, Vec<Option<[f32; 4]>>, Vec<String>);

/// A page mounted, with the component that holds it.
struct Page {
    dom: Rc<RefCell<Document>>,
    _page: Box<dyn std::any::Any>,
}

impl Page {
    fn mount(rows: usize, instances: bool) -> Self {
        let (dom, body) = document();
        dom.borrow_mut().set_instances(instances);
        let page: Box<dyn std::any::Any> = match rows {
            40 => Box::new(LaneRows40::mount(&dom, body, LaneRows40Props {})),
            400 => Box::new(LaneRows400::mount(&dom, body, LaneRows400Props {})),
            other => panic!("no lane rows page of {other} rows"),
        };
        let page = Self { dom, _page: page };
        page.update();
        page
    }

    fn update(&self) {
        self.dom
            .borrow_mut()
            .update(VIEW)
            .expect("the page updates");
    }

    fn seen(&self) -> Seen {
        let doc = self.dom.borrow();
        let framed = doc.update_counts().lanes_framed;
        (framed, tree(&doc), boxes(&doc), scene(&doc))
    }
}

#[test]
fn each_literal_row_mounts_compact_and_the_list_keeps_its_framed_lane() {
    // Given, When
    let (ours, control) = (Page::mount(40, true), Page::mount(40, false));

    // Then
    let live = ours.dom.borrow().compact_counts().live;
    assert_eq!(
        live,
        40,
        "each row a compact region: {:?}\n{FIX}",
        ours.dom.borrow().compact_counts()
    );
    let framed = ours.dom.borrow().update_counts().lanes_framed;
    assert_eq!(framed, 1, "the list's lane frames its rows\n{FIX}");
    assert_eq!(ours.seen(), control.seen(), "{FIX}");
}

#[test]
fn inserting_a_row_leaves_the_page_as_the_control_leaves_it() {
    // Given
    let (ours, control) = (Page::mount(40, true), Page::mount(40, false));

    // When
    step(&ours, 40, "row-insert");
    step(&control, 40, "row-insert");

    // Then
    assert_eq!(ours.seen(), control.seen(), "{FIX}");
}

/// The steps the measurement counts, after the mount's first update.
const STEPS: [&str; 2] = ["row-insert", "idle"];

/// The one function Callgrind collects inside, one dump per part.
#[inline(never)]
fn lane_measured(part: &mut dyn FnMut()) {
    part();
}

/// A new row with its mark, as the page's rows are, put in the list
/// before row `at`: the lane moves the later rows' frames and nothing
/// in them.
fn insert_row(doc: &mut Document, at: usize) {
    let before = by_class(doc, "row")[at];
    let list = by_class(doc, "list")[0];
    let (row, mark) = (doc.create_element("div"), doc.create_element("div"));
    doc.set_attribute(row, "class", "row r1");
    doc.set_attribute(mark, "class", "mark");
    doc.append(row, mark);
    doc.insert_before(list, row, Some(before));
}

fn step(page: &Page, rows: usize, name: &str) {
    match name {
        "row-insert" => {
            insert_row(&mut page.dom.borrow_mut(), rows / 2);
            page.update();
        }
        _ => page.update(),
    }
}

#[test]
#[ignore = "measurement: run with --include-ignored under Callgrind, LANE_ROWS and LANE_INSTANCES set"]
fn lane_rows_work() {
    let rows: usize = std::env::var("LANE_ROWS").map_or(40, |r| r.parse().expect("LANE_ROWS"));
    let instances = std::env::var("LANE_INSTANCES").map_or(true, |v| v != "0");
    let mut page = None;
    lane_measured(&mut || page = Some(Page::mount(rows, instances)));
    let page = page.expect("mounted");
    report(&page, rows, instances, "mount");
    for name in STEPS {
        lane_measured(&mut || step(&page, rows, name));
        report(&page, rows, instances, name);
    }
}

fn report(page: &Page, rows: usize, instances: bool, name: &str) {
    let doc = page.dom.borrow();
    let counts = doc.update_counts();
    eprintln!(
        "lane-rows rows {rows} instances {instances} step {name} lanes_framed {} boxes_built {} \
         boxes_laid_out {} boxes_placed {} boxes_painted {} scene_items_built {} compact_live {}",
        counts.lanes_framed,
        counts.boxes_built,
        counts.boxes_laid_out,
        counts.boxes_placed,
        counts.boxes_painted,
        counts.scene_items_built,
        doc.compact_counts().live
    );
}
