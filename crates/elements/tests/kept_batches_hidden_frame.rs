//! Kept batches around steps that show nothing and are in another
//! scroll frame, or a framed lane's rows, than the shown steps either
//! side of them
//! (`kept_batches.rs`, `scene_view.rs` `framed_batches`): those two
//! share a batch, as they do around a culled item in one frame
//! (`vapors_scene::batched`), and batching the scene afresh says the
//! same.

use crate::support;

use support::lane_page::header_list;
use support::{document, element, viewport};
use vapors_elements::{KeptBatched, Painted};
use vapors_scene::{Rect, Run};

/// `.rows` scrolls and clips at 8 px. In it: `.row`, 4 px of red;
/// `.inner`, 2 px tall, which scrolls too, its `.deep` 10 px down and
/// so clipped away; and `.after`, 20 px of blue, 2 px of it inside
/// `.rows`. `overflow: hidden` would not do: a box that only clips is
/// no scroll frame.
const CSS: &str = ".rows { overflow: auto; width: 32px; height: 8px; } \
    .row { height: 4px; background-color: #f00; } \
    .inner { overflow: auto; height: 2px; } \
    .gap { height: 10px; } \
    .deep { height: 4px; background-color: #00f; } \
    .after { height: 20px; background-color: #00f; }";

const VIEW: Rect = Rect {
    left: 0.0,
    top: 0.0,
    right: 32.0,
    bottom: 32.0,
};

/// The page of `CSS`, and its `.inner`.
fn page() -> (vapors_elements::Document, vapors_dom::NodeId) {
    let mut doc = document();
    doc.add_stylesheet("app.css", &format!("body {{ margin: 0; }} {CSS}"))
        .expect("parses");
    let body = doc.body();
    let rows = element(&mut doc, body, "div", "rows");
    element(&mut doc, rows, "div", "row");
    let inner = element(&mut doc, rows, "div", "inner");
    element(&mut doc, inner, "div", "gap");
    element(&mut doc, inner, "div", "deep");
    element(&mut doc, rows, "div", "after");
    (doc, inner)
}

/// A 30 px header quad; a list of 100 rows of text below it, which is
/// a framed lane; and `.pin`, a positioned quad over the header, which
/// is painted after the rows.
const LANE_CSS: &str = "body { margin: 0; } .head { height: 30px; background-color: #f00; } \
    .row { display: flex; height: 20px; } .cell { width: 40px; } \
    .pin { position: absolute; top: 0; left: 50px; width: 10px; height: 5px; \
    background-color: #00f; }";

/// How many quads each of `kept`'s batches holds.
fn quad_batches(kept: &KeptBatched) -> Vec<usize> {
    let quads = |batch: &vapors_scene::Batch| match &batch.run {
        Run::Quads(quads) => quads.len(),
        other => panic!("not quads: {other:?}"),
    };
    kept.batched.batches.iter().map(quads).collect()
}

/// "quads" or "texts", `batch`'s kind.
fn kind(batch: &vapors_scene::Batch) -> &'static str {
    match &batch.run {
        Run::Quads(_) => "quads",
        Run::Texts(_) => "texts",
        other => panic!("neither quads nor texts: {other:?}"),
    }
}

/// Asserts that `kept` is `painted`'s scene batched afresh at `view`.
fn assert_afresh(kept: KeptBatched, painted: &Painted, view: Rect) {
    let fresh = painted.fresh_batches(view);
    assert_eq!(
        (kept.batched, kept.frames, kept.rows),
        (fresh.batched, fresh.frames, fresh.rows)
    );
}

#[test]
fn the_steps_either_side_of_a_hidden_step_in_another_frame_share_a_batch() {
    // Given: no thumbs, which would be quads between the steps
    let (mut doc, inner) = page();
    doc.set_thumbs_shown(false);

    // When: drawn (a debug build compares the kept batches with the
    // scene batched afresh, and panics when they differ)
    let painted = doc.update(viewport(32.0, 32.0)).expect("updates");
    let kept = painted.kept_batches(VIEW).clone();

    // Then: `.row` and `.after` in one batch, `.deep` culled
    assert_eq!((quad_batches(&kept), kept.batched.culled), (vec![2], 1));
    assert_afresh(kept, painted, VIEW);
    // and `.inner` scrolls, so `.deep` is in its frame, not `.rows`'
    assert!(doc.scroll_node_by(inner, [0.0, 1.0]), "`.inner` scrolls");
}

#[test]
fn the_steps_either_side_of_a_framed_lane_out_of_view_share_a_batch() {
    // Given: the page of `LANE_CSS`, its rows a framed lane
    let size = viewport(400.0, 300.0);
    let page = header_list(100, LANE_CSS, size);
    let mut doc = page.doc.borrow_mut();
    let body = doc.body();
    element(&mut doc, body, "div", "pin");
    doc.update(size).expect("updates");
    assert_eq!(doc.update_counts().lanes_framed, 1);

    // When: drawn on a target that ends 10 px above the rows (a row's
    // text inks about 7 px above its box)
    let view = Rect::new(0.0, 0.0, 400.0, 20.0);
    let painted = doc.painted().expect("updated");
    let kept = painted.kept_batches(view).clone();

    // Then: the header and `.pin` in one batch
    assert_eq!(quad_batches(&kept), [2]);
    assert_afresh(kept, painted, view);
    // and on the whole page the rows' text is painted between the two
    let whole = painted.kept_batches(Rect::new(0.0, 0.0, 400.0, 300.0));
    let kinds: Vec<_> = whole.batched.batches.iter().map(kind).collect();
    assert_eq!(kinds, ["quads", "texts", "quads"]);
}
