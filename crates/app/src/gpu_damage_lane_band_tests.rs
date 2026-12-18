//! Frames after rows of a framed, clipped list are removed or put in
//! draw only their damage (entry 321, slice 5), and are right:
//! every pixel that differs from the frame before lies inside the
//! update's damage (`Painted::damage_since`), and the frame equals a
//! full draw of the same state. The list hides its overflow with rounded
//! corners, has a background, border and shadow, and a sibling follows
//! it, so ink that its height moves is checked too. A reorder still draws
//! whole (`OrderWalked`, outside the slice), and is right.

use std::cell::RefCell;
use std::rc::Rc;

use vapors_dom::{Dom, NodeId};
use vapors_elements::Document;
use vapors_gpu_harness::{Gpu, gpu};
use vapors_scene::Rect;
use vapors_text::FontSystem;

use crate::gpu_hover_tests::{draw, full_draw};
use crate::{Drew, ElementsApp};

pub(crate) const SIZE: u32 = 320;
/// Rows 2px tall, so the list ends in the view and the sibling shows.
const CSS: &str = "body { margin: 0; } .head { height: 40px; } \
    .list { overflow: hidden; border-radius: 12px; } \
    .row { height: 2px; background-color: #e5e7eb; } \
    .row.odd { background-color: #6366f1; } \
    .after { height: 30px; background-color: #f59e0b; } \
    .scroller { overflow-y: auto; height: 120px; }";
/// The list's own ink: its repaint as its height changes covers its box,
/// so a band cut short goes unseen under it (`INKLESS` shows it).
const INKED: &str = ".list { background-color: #fff; border: 1px solid #ccc; \
    box-shadow: 0 4px 12px #0003; }";
const INKLESS: &str = "";
/// Whether a sibling follows the list: its move as the list's height
/// changes covers the strip between the old and new clip bottoms too.
pub(crate) const AFTER: bool = true;

/// The page and its list and rows, under body or a scroll container.
pub(crate) struct Page {
    pub(crate) doc: Rc<RefCell<Document>>,
    list: NodeId,
    pub(crate) rows: Vec<NodeId>,
}

/// The page with `rows` rows: at least `FRAMED_CHILDREN` (32), so the
/// list is a framed lane.
pub(crate) fn page(scrolled: bool, rows: usize, (ink, after): (&str, bool)) -> Page {
    let mut doc = Document::new(FontSystem::bundle_only());
    doc.add_stylesheet("band.css", &format!("{CSS} {ink}"))
        .expect("parses");
    let under = |doc: &mut Document, parent: NodeId, class: &str| {
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", class);
        doc.append(parent, node);
        node
    };
    let body = doc.body();
    let parent = if scrolled {
        under(&mut doc, body, "scroller")
    } else {
        body
    };
    under(&mut doc, parent, "head");
    let list = under(&mut doc, parent, "list");
    let rows = (0..rows)
        .map(|i| under(&mut doc, list, if i % 2 == 1 { "row odd" } else { "row" }))
        .collect();
    if after {
        under(&mut doc, parent, "after");
    }
    Page {
        doc: Rc::new(RefCell::new(doc)),
        list,
        rows,
    }
}

/// The first pixel that differs between `before` and `after` outside
/// every rect of `damage`, each grown out to whole pixels as the
/// renderer's scissors are.
fn outside(before: &[u8], after: &[u8], damage: &[Rect]) -> Option<(usize, usize)> {
    let size = SIZE as usize;
    let inside = |x: usize, y: usize| {
        #[allow(clippy::cast_precision_loss)] // pixel coordinates are small
        let (x, y) = (x as f32, y as f32);
        damage
            .iter()
            .any(|r| x + 1.0 > r.left && x < r.right && y + 1.0 > r.top && y < r.bottom)
    };
    let pixels = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after.as_chunks::<4>().0);
    pixels
        .enumerate()
        .find(|(i, (a, b))| a != b && !inside(i % size, i / size))
        .map(|(i, _)| (i % size, i / size))
}

/// Applies `edit` to `page` and its `twin`, draws a frame; asserts it
/// drew regions, changed nothing outside its damage, and equals a full
/// draw of the twin. Returns the frame.
fn step(
    gpu: &Gpu,
    (app, before): (&mut ElementsApp, Vec<u8>),
    pages: (&Page, &Page),
    edit: impl Fn(&Page),
) -> Vec<u8> {
    let (page, twin) = pages;
    let drawn = page.doc.borrow().painted().expect("painted").revision();
    edit(page);
    edit(twin);
    let after = draw(app, gpu, SIZE);
    let drew = app.frame_counts().drew;
    let framed = page.doc.borrow().update_counts().lanes_framed;
    assert!(
        framed > 0,
        "the list is not a framed lane, so this tests no band"
    );
    let damage = page
        .doc
        .borrow()
        .painted()
        .expect("painted")
        .damage_since(drawn)
        .map(<[Rect]>::to_vec);
    assert!(
        matches!(drew, Drew::Regions(n) if n > 0),
        "drew {drew:?}, damage {damage:?}"
    );
    let damage = damage.expect("known damage");
    assert_eq!(
        outside(&before, &after, &damage),
        None,
        "a pixel changed outside {damage:?}"
    );
    assert!(
        after == full_draw(&twin.doc, gpu, SIZE),
        "the frame differs from a full draw"
    );
    after
}

pub(crate) fn remove(at: usize) -> impl Fn(&Page) {
    move |page| page.doc.borrow_mut().remove(page.rows[at])
}

#[test]
fn gpu_rows_removed_and_put_in_draw_only_their_damage() {
    let gpu = gpu();
    // 40 rows, so the damage (the list's clip and its own ink, which its
    // height moves) stays under the renderer's cut-over to a whole draw
    // (`damage_regions.rs` `CUT_OVER`, half the target)
    let (page, twin) = (
        page(false, 40, (INKED, AFTER)),
        page(false, 40, (INKED, AFTER)),
    );
    let mut app = ElementsApp::new(page.doc.clone());
    let mut frame = draw(&mut app, &gpu, SIZE);
    let put_in = |page: &Page| {
        let mut doc = page.doc.borrow_mut();
        let node = doc.create_element("div");
        doc.set_attribute(node, "class", "row odd");
        doc.insert_before(page.list, node, Some(page.rows[9]));
    };
    // The first row removed changes the list's top row, which a band
    // starting a row low would miss.
    let edits = [&remove(0) as &dyn Fn(&Page), &remove(3), &put_in];
    for edit in edits {
        frame = step(&gpu, (&mut app, frame), (&page, &twin), edit);
    }
}

#[test]
fn gpu_a_row_removed_above_a_scrolled_view_draws_only_its_damage() {
    let gpu = gpu();
    let (page, twin) = (
        page(true, 100, (INKED, AFTER)),
        page(true, 100, (INKED, AFTER)),
    );
    for p in [&page, &twin] {
        let scroller = {
            let doc = p.doc.borrow();
            doc.children(doc.body())[0]
        };
        p.doc
            .borrow_mut()
            .update(vapors_elements::Viewport {
                width: 320.0,
                height: 320.0,
                scale: 1.0,
            })
            .expect("updates");
        assert!(p.doc.borrow_mut().scroll_node_by(scroller, [0.0, 100.0]));
    }
    let mut app = ElementsApp::new(page.doc.clone());
    let frame = draw(&mut app, &gpu, SIZE);
    step(&gpu, (&mut app, frame), (&page, &twin), remove(10));
}

#[test]
fn gpu_a_reordered_row_draws_whole_and_right() {
    let gpu = gpu();
    let (page, twin) = (
        page(false, 100, (INKED, AFTER)),
        page(false, 100, (INKED, AFTER)),
    );
    let mut app = ElementsApp::new(page.doc.clone());
    draw(&mut app, &gpu, SIZE);
    for p in [&page, &twin] {
        p.doc
            .borrow_mut()
            .insert_before(p.list, p.rows[20], Some(p.rows[12]));
    }
    let after = draw(&mut app, &gpu, SIZE);
    let drew = app.frame_counts().drew;
    assert!(matches!(drew, Drew::Whole(_)), "drew {drew:?}");
    assert!(
        after == full_draw(&twin.doc, &gpu, SIZE),
        "the frame differs from a full draw"
    );
}

#[test]
fn gpu_rows_removed_from_a_list_with_no_ink_draw_only_their_damage() {
    // Given: nothing of the list's own repaints as its height changes and
    // nothing follows it (as the dashboard's orders card is last in its
    // content), so only the band covers its old last rows and first row
    let gpu = gpu();
    let bare = (INKLESS, !AFTER);
    let (page, twin) = (page(false, 40, bare), page(false, 40, bare));
    let mut app = ElementsApp::new(page.doc.clone());
    let mut frame = draw(&mut app, &gpu, SIZE);
    // the last row removed: nothing moves, its old pixels just go
    for edit in [remove(39), remove(0), remove(3)] {
        frame = step(&gpu, (&mut app, frame), (&page, &twin), edit);
    }
}
