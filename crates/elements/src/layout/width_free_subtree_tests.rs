//! Width-free answers through a subtree: a box is width-free only when
//! every box below it is, so no descendant can resolve a length against
//! the space the box is offered, whatever lays it out (`tree_cache.rs`).

use vapors_dom::{Dom, NodeId};

use super::width_free_page::{assert_as_fresh, at, div, laid_out, page};
use crate::document::Document;

/// An absolutely placed flex column sized by its content, holding an
/// auto-width block with a 50 px box in it: Taffy measures the column's
/// items against the width it offers the column (taffy flexbox.rs, the
/// hypothetical cross size), and the block resolves its child's margin
/// against that.
const COLUMN: &str = "body { margin: 0 } .row { position: relative; height: 40px } \
    .b { position: absolute; left: 0; top: 0; display: flex; flex-direction: column } \
    .mid { height: 20px } .c { width: 50px; height: 10px } .pct { margin-left: 10% }";

fn column_page(class: &'static str) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let row = div(doc, body, "row", None);
        let column = div(doc, row, "b", None);
        let mid = div(doc, column, "mid", None);
        div(doc, mid, class, None);
    }
}

fn the_c(doc: &Document) -> NodeId {
    let row = doc.children(doc.body())[0];
    doc.children(doc.children(doc.children(row)[0])[0])[0]
}

#[test]
fn a_flex_column_with_a_percentage_margin_below_it_is_laid_out_again() {
    // Given
    let mut doc = page(COLUMN, 400.0, &column_page("c pct"));
    // When
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        COLUMN,
        200.0,
        &column_page("c pct"),
        "a grandchild's % margin",
    );
}

#[test]
fn a_descendant_restyled_to_read_the_offered_width_ends_its_ancestors_reuse() {
    // Given: the column kept through a narrowing, nothing below it
    // reading its width
    let mut doc = page(COLUMN, 400.0, &column_page("c"));
    doc.update(at(300.0)).expect("updates");
    assert_as_fresh(&doc, COLUMN, 300.0, &column_page("c"), "before the restyle");
    // When: the grandchild takes a % margin, then the row narrows
    let c = the_c(&doc);
    doc.set_attribute(c, "class", "c pct");
    doc.update(at(300.0)).expect("updates");
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        COLUMN,
        200.0,
        &column_page("c pct"),
        "after the restyle",
    );
}

#[test]
fn a_descendant_restyled_to_read_the_offered_width_is_not_answered_from_an_older_exact_entry() {
    // Given: the column laid out at 400 px, then kept through a
    // narrowing to 300 px, its answers stored under their exact keys
    // as well as width-free
    let mut doc = page(COLUMN, 400.0, &column_page("c"));
    doc.update(at(300.0)).expect("updates");
    // When: the grandchild takes a % margin, and the row widens back to
    // 400 px, a width the column has an exact answer for from before
    let c = the_c(&doc);
    doc.set_attribute(c, "class", "c pct");
    doc.update(at(300.0)).expect("updates");
    assert_as_fresh(&doc, COLUMN, 300.0, &column_page("c pct"), "restyled");
    doc.update(at(400.0)).expect("updates");
    // Then
    assert_as_fresh(&doc, COLUMN, 400.0, &column_page("c pct"), "widened");
}

#[test]
fn a_descendant_restyled_to_stop_reading_the_offered_width_answers_as_fresh() {
    // Given: a grandchild with a % margin
    let mut doc = page(COLUMN, 400.0, &column_page("c pct"));
    // When: it loses it, then the row narrows twice
    let c = the_c(&doc);
    doc.set_attribute(c, "class", "c");
    doc.update(at(300.0)).expect("updates");
    doc.update(at(200.0)).expect("updates");
    // Then
    assert_as_fresh(&doc, COLUMN, 200.0, &column_page("c"), "after the restyle");
}

/// Auto-width blocks in a start-aligned flex column: each measured for
/// its content against the width it is offered. `.d` answers 50 px at
/// 400 px, as `.c` does, and 40 px at 300.
const NESTED: &str = "body { margin: 0 } .p { display: flex; flex-direction: column; align-items: flex-start } \
    .c { width: 50px; height: 10px } .d { width: 10px; height: 10px; margin-left: 10% }";

/// `.p` holding `levels` auto-width blocks, one in another, the
/// innermost holding `.{inner}`.
fn nested_page(levels: usize, inner: &'static str) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let mut parent = div(doc, body, "p", None);
        for _ in 0..levels {
            parent = div(doc, parent, "b", None);
        }
        div(doc, parent, inner, None);
    }
}

/// The innermost `.b`, its `.c` swapped for a `.d`.
fn swap_inner(doc: &mut Document, levels: usize) {
    let mut parent = doc.children(doc.body())[0];
    for _ in 0..levels {
        parent = doc.children(parent)[0];
    }
    let old = doc.children(parent)[0];
    doc.remove(old);
    div(doc, parent, "d", None);
}

/// A child swapped under a box is settled as resized (owners (0, 1, 0)
/// observed), which clears the ancestors' caches, so neither test below
/// reaches the replay of a width-free hit (`tree.rs` records it in
/// `asked`) or the lookup's re-check of the rule (`tree_cache.rs`):
/// both guard against a change that settles such a swap in isolation.
#[test]
fn a_child_swapped_after_a_kept_narrowing_answers_as_fresh() {
    // Given: a block kept through a narrowing
    let mut doc = page(NESTED, 400.0, &nested_page(1, "c"));
    doc.update(at(300.0)).expect("updates");
    // When: its child is swapped for one that answers the same only at 400 px
    swap_inner(&mut doc, 1);
    doc.update(at(300.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        NESTED,
        300.0,
        &nested_page(1, "d"),
        "rebuilt after a narrowing",
    );
}

#[test]
fn a_grandchild_swapped_for_one_reading_the_width_answers_as_fresh_after_a_narrowing() {
    // Given: two blocks, one in the other, stored width-free at 400 px
    let mut doc = page(NESTED, 400.0, &nested_page(2, "c"));
    // When: the inner one's child is swapped for one answering the same
    // at 400 px, which keeps the outer one's cache, then the page narrows
    swap_inner(&mut doc, 2);
    doc.update(at(400.0)).expect("updates");
    doc.update(at(300.0)).expect("updates");
    // Then
    assert_as_fresh(
        &doc,
        NESTED,
        300.0,
        &nested_page(2, "d"),
        "an ancestor after the swap",
    );
}

/// An absolutely placed cell at a fixed left holding `parts` words.
const PARTS: &str = "body { margin: 0 } .row { position: relative; height: 40px } \
    .cell { position: absolute; left: 24px; top: 0; display: flex; font-size: 10px }";

fn parts_page(parts: usize) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let row = div(doc, body, "row", None);
        let cell = div(doc, row, "cell", None);
        for _ in 0..parts {
            div(doc, cell, "part", Some("a"));
        }
    }
}

#[test]
fn a_box_is_width_free_only_while_its_subtree_is_within_the_walk_budget() {
    for (parts, kept) in [(4, true), (40, false)] {
        // Given
        let mut doc = page(PARTS, 600.0, &parts_page(parts));
        let cell = doc.children(doc.children(doc.body())[0])[0];
        // When: narrowed, the parts still fitting on one line
        doc.update(at(500.0)).expect("updates");
        // Then
        assert_eq!(
            !laid_out(&doc, cell),
            kept,
            "{parts} parts: kept {kept} expected (tree_cache.rs WALK_BUDGET)"
        );
        assert_as_fresh(&doc, PARTS, 500.0, &parts_page(parts), "parts");
    }
}

/// A flex box whose one item has a 10 px basis under its text: Taffy
/// sizes it from the basis under a definite width and from the text's
/// min-content under a max-content one (flexbox.rs,
/// determine_container_main_size), inside a column that is asked both
/// ways when its parent becomes a flex row.
const BASIS: &str = "body { margin: 0 } .w.row { display: flex } \
    .c { display: flex; flex-direction: column; align-items: flex-start } \
    .f { width: 200px; height: 10px } .e { display: flex } .d { flex-basis: 10px }";

fn basis_page(class: &'static str) -> impl Fn(&mut Document, NodeId) {
    move |doc, body| {
        let w = div(doc, body, class, None);
        let column = div(doc, w, "c", None);
        div(doc, column, "f", None);
        let flex = div(doc, column, "e", None);
        div(doc, flex, "d", Some("hello"));
    }
}

#[test]
fn a_flex_box_answers_a_max_content_ask_and_a_definite_one_apart() {
    // Given: laid out in a block, its answer for a definite width stored
    let mut doc = page(BASIS, 400.0, &basis_page("w"));
    assert_as_fresh(&doc, BASIS, 400.0, &basis_page("w"), "in a block");
    // When: the wrapper becomes a flex row, which asks for max-content
    let w = doc.children(doc.body())[0];
    doc.set_attribute(w, "class", "w row");
    doc.update(at(400.0)).expect("updates");
    // Then
    assert_as_fresh(&doc, BASIS, 400.0, &basis_page("w row"), "in a flex row");
}
