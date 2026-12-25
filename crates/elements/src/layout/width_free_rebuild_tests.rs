//! Width-free answers above a rebuilt subtree: a rebuilt box that
//! answers as the box it replaced keeps its ancestors' caches
//! (`isolated.rs`), width-free answers among them, so the lookup must
//! check the rule again before reading one (`tree_width_free.rs`).

use vapors_dom::{Dom, NodeId};

use super::width_free_page::{assert_as_fresh, at, div, holds_width_free, laid_out, page};
use crate::document::Document;

/// Auto-width blocks in a start-aligned flex column: each measured for
/// its content against the width it is offered. `.d` answers 50 px at
/// 400 px, as `.c` does, and 40 px at 300. `.z` has no height and
/// answers 10 px plus a tenth of the width offered: beside a `.c` its
/// parent answers 50 px up to 400 px, and 70 px at 600.
const NESTED: &str = "body { margin: 0 } .p { display: flex; flex-direction: column; align-items: flex-start } \
    .c { width: 50px; height: 10px } .d { width: 10px; height: 10px; margin-left: 10% } \
    .z { width: 10px; height: 0; margin-left: 10% }";

/// `.p` holding `levels` auto-width blocks, one in another, the
/// innermost holding `.{inner}`, then `.{beside}` when given.
fn nested_page(
    levels: usize,
    inner: &'static str,
    beside: Option<&'static str>,
) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let mut parent = div(doc, body, "p", None);
        for _ in 0..levels {
            parent = div(doc, parent, "b", None);
        }
        div(doc, parent, inner, None);
        if let Some(beside) = beside {
            div(doc, parent, beside, None);
        }
    }
}

/// The `.b` at depth `level` (1 the outermost).
fn block(doc: &Document, level: usize) -> NodeId {
    let mut parent = doc.children(doc.body())[0];
    for _ in 0..level {
        parent = doc.children(parent)[0];
    }
    parent
}

/// The innermost `.b`, its `.c` swapped for a `.d`.
fn swap_inner(doc: &mut Document, levels: usize) {
    let parent = block(doc, levels);
    let old = doc.children(parent)[0];
    doc.remove(old);
    div(doc, parent, "d", None);
}

/// A child swapped under a box is settled as resized (owners (0, 1, 0)
/// observed: the `.d` answers a max-content ask otherwise than the
/// `.c`), which clears the ancestors' caches, so neither swap test
/// reaches the replay of a width-free hit (`tree.rs` records it in
/// `asked`) or the lookup's re-check of the rule: both guard against a
/// change that settles such a swap in isolation.
#[test]
fn a_child_swapped_after_a_kept_narrowing_answers_as_fresh() {
    // Given: a block kept through a narrowing
    let mut doc = page(NESTED, 400.0, &nested_page(1, "c", None));
    doc.update(at(300.0)).expect("updates");
    // When: its child is swapped for one that answers the same only at 400 px
    swap_inner(&mut doc, 1);
    doc.update(at(300.0)).expect("updates");
    // Then
    let fresh = nested_page(1, "d", None);
    assert_as_fresh(&doc, NESTED, 300.0, &fresh, "rebuilt after a narrowing");
}

#[test]
fn a_grandchild_swapped_for_one_reading_the_width_answers_as_fresh_after_a_narrowing() {
    // Given: two blocks, one in the other, stored width-free at 400 px
    let mut doc = page(NESTED, 400.0, &nested_page(2, "c", None));
    // When: the inner one's child is swapped for one answering the same
    // at 400 px, then the page narrows
    swap_inner(&mut doc, 2);
    doc.update(at(400.0)).expect("updates");
    doc.update(at(300.0)).expect("updates");
    // Then
    let fresh = nested_page(2, "d", None);
    assert_as_fresh(&doc, NESTED, 300.0, &fresh, "an ancestor after the swap");
}

#[test]
fn a_block_whose_rebuilt_child_now_reads_the_width_is_laid_out_again_on_a_widening() {
    // Given: two blocks, one in the other, stored width-free at 400 px;
    // a `.z` joins the inner one, which answers as before at every ask,
    // so the outer one keeps its width-free answers
    let mut doc = page(NESTED, 400.0, &nested_page(2, "c", None));
    let inner = block(&doc, 2);
    div(&mut doc, inner, "z", None);
    doc.update(at(400.0)).expect("updates");
    let outer = block(&doc, 1);
    assert!(!laid_out(&doc, outer), "the outer block kept");
    assert!(holds_width_free(&doc, outer), "its width-free answers kept");
    // When: the page widens, where only the rule, checked again,
    // refuses them
    doc.update(at(600.0)).expect("updates");
    // Then
    let fresh = nested_page(2, "c", Some("z"));
    assert_as_fresh(&doc, NESTED, 600.0, &fresh, "after the insert");
}
