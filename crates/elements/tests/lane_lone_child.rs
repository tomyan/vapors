//! A block container with one child under a list of 32 or more rows is
//! laid out by Taffy with no lane of its own (`layout/lane_lone.rs`), and
//! so never frames its child. Under a framed list that loses nothing:
//! its boxes are placed in the row's frame, near zero. The two cases the
//! relaxed guard there declares are pinned here by the f32 spacing at
//! their depth: a list whose rows are not frames, and a row taller than
//! the depth a lane frames at.

use crate::support::{document, element};
use vapors_dom::NodeId;
use vapors_elements::{Document, UpdateCounts, Viewport};

const VIEW: Viewport = Viewport {
    width: 400.0,
    height: 400.0,
    scale: 1.0,
};

/// Every row is a block holding one `holder`, which holds one 52 px
/// `inner`, which holds a pill 15.5 px down it.
const ROWS: &str = "body { margin: 0; } .list { width: 300px; height: 156px; overflow-y: auto; } \
     .row { height: 52px; } .inner { height: 52px; box-sizing: border-box; padding-top: 15.5px; } \
     .pill { width: 20px; height: 21px; }";

struct Page {
    doc: Document,
    list: NodeId,
    content: NodeId,
    pills: Vec<NodeId>,
}

/// A row under `content` whose holder holds one inner, which holds a pill.
fn row(doc: &mut Document, content: NodeId, class: &str) -> NodeId {
    let row = element(doc, content, "div", class);
    let holder = element(doc, row, "div", "holder");
    let inner = element(doc, holder, "div", "inner");
    element(doc, inner, "div", "pill")
}

/// A 156 px list holding a `first` child, then `rows` rows, styled by
/// `ROWS` and `css`.
fn page(first: &str, rows: usize, css: &str) -> Page {
    let mut doc = document();
    let body = doc.body();
    let list = element(&mut doc, body, "div", "list");
    let content = element(&mut doc, list, "div", "content");
    element(&mut doc, content, "div", first);
    let pills = (0..rows).map(|_| row(&mut doc, content, "row")).collect();
    doc.add_stylesheet("app.css", &format!("{ROWS} {css}"))
        .expect("parses");
    Page {
        doc,
        list,
        content,
        pills,
    }
}

/// The last three pills' tops once the list is scrolled to its end, and
/// the counts of the update that laid it out (the debug build checks
/// every placement against a fresh one).
fn last_pills_at_the_end(page: &mut Page) -> (Vec<f32>, UpdateCounts) {
    page.doc.update(VIEW).expect("updates");
    let counts = page.doc.update_counts();
    page.doc.scroll_to(page.list, [0.0, f32::MAX]);
    page.doc.update(VIEW).expect("updates");
    let painted = page.doc.painted().expect("painted");
    let top = |pill: &NodeId| painted.border_box(*pill).expect("a box").y;
    (page.pills.iter().rev().take(3).map(top).collect(), counts)
}

/// The pills' tops when the last row's bottom is at the bottom of the
/// 156 px list: each pill 15.5 px down its 52 px row.
const EXACT: [f32; 3] = [119.5, 67.5, 15.5];

/// The gap between `depth` and the next f32 above it: what one rounding
/// to f32 can move a coordinate that far down a scroll frame by.
fn spacing(depth: f32) -> f32 {
    f32::from_bits(depth.to_bits() + 1) - depth
}

#[test]
fn under_a_framed_list_52_million_px_down_a_lone_childs_boxes_are_exact() {
    // Given: forty rows below a spacer of 999,960 rows, a lane framed by
    // its count
    let spacer = ".spacer { height: 51997920px; }";
    let mut page = page("spacer", 40, spacer);

    // When
    let (tops, counts) = last_pills_at_the_end(&mut page);

    // Then: the half pixels are kept, as each row is a frame of its own
    assert_eq!(counts.lanes_unframed, 0, "{counts:?}");
    assert_eq!(tops, EXACT);
}

#[test]
fn under_a_list_that_is_not_framed_a_lone_childs_boxes_are_within_the_f32_spacing() {
    // Given: the same rows, 52,000,000 px down, in a list a lane cannot
    // frame: its first child is a scroll container
    let spacer = ".scroller { height: 51997920px; overflow-y: auto; }";
    let mut page = page("scroller", 40, spacer);

    // When
    let (tops, counts) = last_pills_at_the_end(&mut page);

    // Then: the rows are placed in f32 (the relaxation at
    // `Lane::framing`), and each pill within one f32 step at that depth
    // of its exact place: 4 px at 52,000,000 px
    assert_eq!(counts.lanes_unframed, 1, "{counts:?}");
    let step = spacing(52_000_000.0);
    assert_eq!(step, 4.0);
    for (top, exact) in tops.iter().zip(EXACT) {
        assert!((top - exact).abs() <= step, "{tops:?}, exact {EXACT:?}");
    }
}

#[test]
fn nine_million_px_down_a_single_row_a_lone_childs_boxes_are_within_the_f32_spacing() {
    // Given: a framed list of forty rows whose last row holds its inner
    // 9,000,000 px down it, past the depth a lane frames at
    let tall = ".spacer { height: 52px; } .row.tall { height: auto; } \
                .tall .holder { padding-top: 9000000px; }";
    let mut page = page("spacer", 39, tall);
    let pill = row(&mut page.doc, page.content, "row tall");
    page.pills.push(pill);

    // When
    let (tops, counts) = last_pills_at_the_end(&mut page);

    // Then: the list frames its rows, and the pill in the tall row is
    // within one f32 step at 9,000,000 px (1 px) of its exact place
    assert_eq!(counts.lanes_unframed, 0, "{counts:?}");
    let step = spacing(9_000_000.0);
    assert_eq!(step, 1.0);
    assert!((tops[0] - EXACT[0]).abs() <= step, "{tops:?}");
}
