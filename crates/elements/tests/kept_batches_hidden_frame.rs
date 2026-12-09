//! Kept batches around a step that shows nothing and is in another
//! scroll frame than the shown steps either side of it
//! (`kept_batches.rs`, `scene_view.rs` `framed_batches`): those two
//! share a batch, as they do around a culled item in one frame
//! (`vapors_scene::batched`), and batching the scene afresh says the
//! same.

use crate::support;

use support::{document, element, viewport};
use vapors_scene::{Rect, Run};

/// `.rows` scrolls and clips at 8 px. In it: `.row`, 4 px of red;
/// `.inner`, 2 px tall, which scrolls too, its `.deep` 10 px down and
/// so clipped away; and `.after`, 20 px of blue, 2 px of it inside
/// `.rows`. Only `overflow: auto` boxes that scroll are scroll frames.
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

/// The page of `CSS`.
fn page() -> vapors_elements::Document {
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
    doc
}

#[test]
fn the_steps_either_side_of_a_hidden_step_in_another_frame_share_a_batch() {
    // Given: no thumbs, which would be quads between the steps
    let mut doc = page();
    doc.set_thumbs_shown(false);

    // When: drawn (a debug build compares the kept batches with the
    // scene batched afresh, and panics when they differ)
    let painted = doc.update(viewport(32.0, 32.0)).expect("updates");
    let kept = painted.kept_batches(VIEW).clone();

    // Then: `.row` and `.after` in one batch, `.deep` culled
    let quads: Vec<usize> = kept
        .batched
        .batches
        .iter()
        .map(|batch| match &batch.run {
            Run::Quads(quads) => quads.len(),
            other => panic!("not quads: {other:?}"),
        })
        .collect();
    assert_eq!((quads, kept.batched.culled), (vec![2], 1));
    let fresh = painted.fresh_batches(VIEW);
    assert_eq!(
        (kept.batched, kept.frames, kept.rows),
        (fresh.batched, fresh.frames, fresh.rows)
    );
}
