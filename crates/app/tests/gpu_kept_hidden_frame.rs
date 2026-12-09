//! GPU tier: two quads in one scroll frame with a step between them
//! that shows nothing and is in another frame are drawn from one kept
//! batch (`kept_batches.rs`). The pixels are those of the same page
//! without the hidden step, where the two quads are consecutive in one
//! frame; the frame's clip cuts the second quad, which is taller than
//! the frame; and the page reached by an update, drawn by the painter
//! that drew it before the update, draws as a painter that kept nothing
//! draws that same document.

use crate::support_surface as support;

use support::{BLUE, RED, Rig, WHITE, document, pixel, update};
use vapors_dom::Dom;
use vapors_elements::Document;

/// As `crates/elements/tests/kept_batches_hidden_frame.rs`: `.rows`
/// scrolls and clips at 8 px; `.row` is 4 px of red; `.inner` is 2 px
/// tall, scrolls, and clips `.deep` away; `.after` is 20 px of blue,
/// 2 px inside `.rows`.
const CSS: &str = ".rows { overflow: auto; width: 32px; height: 8px; } \
    .row { height: 4px; background-color: #f00; } \
    .inner { overflow: auto; height: 2px; } \
    .gap { height: 10px; } \
    .deep { height: 4px; background-color: #00f; } \
    .after { height: 20px; background-color: #00f; }";

/// `.rows` with `.row`, an empty `.inner` and `.after`, no thumbs
/// shown (they would be quads between the steps), updated.
fn plain() -> Document {
    let rows = [
        (None, "div", "rows"),
        (Some(0), "div", "row"),
        (Some(0), "div", "inner"),
        (Some(0), "div", "after"),
    ];
    let mut doc = document(CSS, &rows);
    doc.set_thumbs_shown(false);
    update(&mut doc, 1.0);
    doc
}

/// `doc` with `.gap` and `.deep` put in its `.inner`, updated.
fn deepened(mut doc: Document) -> Document {
    let rows = doc.children(doc.body())[0];
    let inner = doc.children(rows)[1];
    for class in ["gap", "deep"] {
        let div = doc.create_element("div");
        doc.set_attribute(div, "class", class);
        doc.append(inner, div);
    }
    update(&mut doc, 1.0);
    doc
}

#[test]
fn gpu_quads_either_side_of_a_hidden_step_in_another_frame_draw_as_without_it() {
    // Given: the page with the hidden step, and without it
    let (deep, without) = (deepened(plain()), plain());

    // When
    let pixels = Rig::new().draw(&deep).expect("paints");
    let expected = Rig::new().draw(&without).expect("paints");

    // Then: `.row`, nothing of `.deep`, the 2 px of `.after` inside
    // `.rows`, and nothing of `.after` below `.rows`' clip (y 8 to 26)
    let column = [1, 5, 7, 8, 16, 25].map(|y| pixel(&pixels, 2, y));
    assert_eq!(column, [RED, WHITE, BLUE, WHITE, WHITE, WHITE]);
    assert!(pixels == expected, "the hidden step changed the pixels");
}

#[test]
fn gpu_a_hidden_step_put_in_by_an_update_draws_as_a_painter_that_kept_nothing() {
    // Given: the page without the hidden step, drawn
    let (mut rig, doc) = (Rig::new(), plain());
    rig.draw(&doc).expect("paints");

    // When: the hidden step is put in, and the same painter draws
    let doc = deepened(doc);
    let pixels = rig.draw(&doc).expect("paints");

    // Then
    let afresh = Rig::new().draw(&doc).expect("paints");
    assert!(
        pixels == afresh,
        "the painter's kept bytes drew other pixels"
    );
}
