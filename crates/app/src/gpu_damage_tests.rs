//! Frames drawn from a paint's damage (`damage_regions.rs`) equal full
//! draws: boxes put in and taken out in flow, absolutely positioned
//! boxes with `z-index: auto` put in over content and taken out, and a
//! fill changed under such a box. The full draw is the same document
//! with everything it keeps forgotten, drawn by a new app. Frames that
//! draw whole are in `gpu_damage_whole_tests.rs`.

use std::{cell::RefCell, rc::Rc};

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::gpu;
use vapors_text::FontSystem;

use crate::gpu_hover_tests::{draw, full_draw};
use crate::{Drew, ElementsApp, WholeReason};

/// Large enough that each case's regions stay under the cut-over to a
/// whole draw (`damage_regions::CUT_OVER`).
const SIZE: u32 = 320;
const CSS: &str = "body { margin: 0; } \
    .row { height: 16px; margin: 2px 8px; background-color: #93c5fd; } \
    .plot { position: relative; height: 60px; margin: 0 8px; background-color: #f3f4f6; } \
    .bar { position: absolute; bottom: 0; left: 10px; width: 12px; height: 40px; \
        background-color: #6366f1; border-radius: 4px 4px 0 0; } \
    .over { position: absolute; top: 4px; left: 4px; width: 60px; height: 76px; \
        background-color: #f59e0bcc; box-shadow: 0 2px 6px #00000080; } \
    .warm { background-color: #fca5a5; }";

pub(crate) struct Page {
    pub(crate) doc: Rc<RefCell<Document>>,
    rows: Vec<NodeId>,
    pub(crate) plot: NodeId,
}

fn page() -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("damage.css", CSS).unwrap();
    let body = doc.body();
    let plot = child(&mut doc, body, "plot");
    child(&mut doc, plot, "bar");
    let rows = (0..4).map(|_| child(&mut doc, body, "row")).collect();
    Page {
        doc: Rc::new(RefCell::new(doc)),
        rows,
        plot,
    }
}

fn child(doc: &mut Document, parent: NodeId, class: &str) -> NodeId {
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    doc.append(parent, node);
    node
}

/// A frame's change, how it drew (`FrameCounts::drew`), and why its
/// damage or splice declined.
pub(crate) type Drawn = (
    &'static str,
    Drew,
    Option<vapors_elements::DamageDecline>,
    Option<vapors_elements::SpliceDecline>,
);

/// Whether every frame drew regions.
fn all_regions(drawn: &[Drawn]) -> bool {
    drawn.iter().all(|d| matches!(d.1, Drew::Regions(_)))
}

/// Applies each change in turn to a page and to a twin of it, drawing
/// a frame of the page after each and holding it to a full draw of the
/// twin; how each frame drew, by its counts.
/// A named change made to a page and its twin alike.
pub(crate) type Change<'a> = (&'static str, &'a dyn Fn(&Page));

pub(crate) fn frames_equal_full_draws(changes: &[Change<'_>]) -> Vec<Drawn> {
    let gpu = gpu();
    let (page, twin) = (page(), page());
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    let mut drawn = Vec::new();
    for (name, change) in changes {
        change(&page);
        change(&twin);
        let pixels = draw(&mut app, &gpu, SIZE);
        let counts = page.doc.borrow().update_counts();
        let drew = app.frame_counts().drew;
        drawn.push((*name, drew, counts.damage_decline, counts.splice_decline));
        assert!(
            pixels == full_draw(&twin.doc, &gpu, SIZE),
            "{name}: the damage draw differs from a full draw"
        );
    }
    drawn
}

pub(crate) fn put(page: &Page, parent: impl Fn(&Page) -> NodeId, class: &str) {
    let parent = parent(page);
    child(&mut page.doc.borrow_mut(), parent, class);
}

/// A child with `class` put in before the plot's first child, ahead of
/// its kept bar, so the splice puts it in (an appended one is declined).
fn put_first_in_plot(page: &Page, class: &str) {
    let mut doc = page.doc.borrow_mut();
    let node = doc.create_element("div");
    doc.set_attribute(node, "class", class);
    let first = doc.children(page.plot).first().copied();
    doc.insert_before(page.plot, node, first);
}

fn take_from_plot(page: &Page, index: usize) {
    let mut doc = page.doc.borrow_mut();
    let node = doc.children(page.plot)[index];
    doc.remove(node);
}

fn take_last(page: &Page, parent: impl Fn(&Page) -> NodeId) {
    let parent = parent(page);
    let mut doc = page.doc.borrow_mut();
    let last = *doc.children(parent).last().expect("a child to take");
    doc.remove(last);
}

fn body(page: &Page) -> NodeId {
    page.doc.borrow().body()
}

#[test]
fn gpu_damage_draws_of_boxes_put_in_and_taken_out_in_flow_equal_full_draws() {
    // When
    let drawn = frames_equal_full_draws(&[
        ("row appended", &|p| put(p, body, "row")),
        ("row taken out", &|p| take_last(p, body)),
    ]);

    // Then: drawn as regions
    assert!(all_regions(&drawn), "{drawn:#?}");
}

#[test]
fn gpu_damage_draws_of_positioned_boxes_over_content_equal_full_draws() {
    // When: an overlay with a shadow put in over the plot's bar, a second
    // bar put in before it, the overlay taken out, then that bar
    let drawn = frames_equal_full_draws(&[
        ("overlay put in", &|p| put_first_in_plot(p, "over")),
        ("bar put in before the overlay", &|p| {
            put_first_in_plot(p, "bar");
        }),
        ("overlay taken out", &|p| take_from_plot(p, 1)),
        ("bar taken out", &|p| take_from_plot(p, 0)),
    ]);

    // Then
    assert!(all_regions(&drawn), "{drawn:#?}");
}

#[test]
fn gpu_damage_draws_of_a_fill_changed_under_an_overlay_equal_full_draws() {
    // When: the plot's fill changes under an overlay that overhangs it
    // into the first row, then that row's
    let drawn = frames_equal_full_draws(&[
        ("overlay put in", &|p| put_first_in_plot(p, "over")),
        ("plot warmed", &|p| {
            p.doc
                .borrow_mut()
                .set_attribute(p.plot, "class", "plot warm");
        }),
        ("row warmed", &|p| {
            p.doc
                .borrow_mut()
                .set_attribute(p.rows[0], "class", "row warm");
        }),
    ]);

    // Then
    assert!(all_regions(&drawn), "{drawn:#?}");
}

#[test]
fn gpu_an_unchanged_frame_draws_no_region() {
    // When
    let drawn = frames_equal_full_draws(&[("nothing", &|_| {})]);

    // Then
    assert_eq!(drawn[0].1, Drew::Regions(0), "{drawn:#?}");
}

#[test]
fn gpu_an_unchanged_frame_counts_no_work() {
    // Given: an app that has drawn its page
    let gpu = gpu();
    let page = page();
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);

    // When: a frame with nothing changed
    draw(&mut app, &gpu, SIZE);

    // Then: no draws and no batches, not the frame before's
    let counts = app.frame_counts();
    let work = (
        counts.total().draw_calls,
        counts.batches_written,
        counts.batches_kept,
    );
    assert_eq!(work, (0, 0, 0), "{counts:#?}");
}

#[test]
fn gpu_a_hard_edged_fill_change_draws_its_box_and_the_one_pixel_fringe_only() {
    // Given: a row with whole-pixel edges, no radius, border or shadow
    let row_box = |p: &Page| {
        let doc = p.doc.borrow();
        let b = doc.painted().unwrap().border_box(p.rows[2]).unwrap();
        (b.x, b.y, b.width, b.height)
    };

    // When: its fill changes, every pixel of it to its outermost row
    // and column
    let gpu = gpu();
    let (page, twin) = (page(), page());
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    for p in [&page, &twin] {
        p.doc
            .borrow_mut()
            .set_attribute(p.rows[2], "class", "row warm");
    }
    let pixels = draw(&mut app, &gpu, SIZE);

    // Then: one region, the box grown by the scene's 1 px fringe
    // (`vapors_scene` FRINGE), equal to a full draw
    let (x, y, width, height) = row_box(&page);
    assert_eq!(
        (x.fract(), y.fract(), width.fract(), height.fract()),
        (0., 0., 0., 0.)
    );
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // whole, small
    let fringed = vapors_scene::Scissor {
        x: x as u32 - 1,
        y: y as u32 - 1,
        width: width as u32 + 2,
        height: height as u32 + 2,
    };
    assert!(
        pixels == full_draw(&twin.doc, &gpu, SIZE),
        "the damage draw differs from a full draw"
    );
    assert_eq!(app.last_regions(), Some(&[fringed][..]));
}

#[test]
fn gpu_a_region_cleared_to_an_odd_canvas_colour_equals_a_full_draws_clear() {
    // When: the canvas takes a colour whose channels are not 0 or 1, a
    // translucent one, then a row is taken out over it
    let drawn = frames_equal_full_draws(&[
        ("canvas coloured", &|p| {
            let mut doc = p.doc.borrow_mut();
            let html = doc.root();
            doc.set_attribute(html, "style", "background-color: #3a7bd5c9;");
        }),
        ("row taken out", &|p| take_last(p, body)),
    ]);

    // Then: the canvas change draws whole, the removal its region
    let shape: Vec<_> = drawn.iter().map(|d| (d.1, d.2)).collect();
    let canvas = Some(vapors_elements::DamageDecline::CanvasOrScale);
    let whole = Drew::Whole(WholeReason::DamageUnknown);
    assert_eq!(
        shape,
        vec![(whole, canvas), (Drew::Regions(1), None)],
        "{drawn:#?}"
    );
}
