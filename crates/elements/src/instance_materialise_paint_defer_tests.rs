//! The far row's member written after a paint, with rows deferred: the
//! row, ordinary once written, is deferred as any row of nodes off
//! screen is, and its readers answer as on the same page with no row
//! deferred, before and after a scroll that builds it.

use vapors_dom::{Dom, NodeId};

use super::{FIX, ROWS, VIEWPORT, built, page};
use crate::document::Document;

/// The far row's name written, then updated, on a page deferring rows
/// when `defer`.
fn written(defer: bool) -> (Document, NodeId) {
    let (mut doc, rows) = page(defer);
    let row = rows[ROWS - 1];
    let name = doc.children(row)[0];
    doc.set_attribute(name, "data-note", "changed");
    doc.update(VIEWPORT).expect("updates");
    assert_eq!(
        doc.compact_root_ids().len(),
        ROWS - 1,
        "that row is ordinary; {FIX}"
    );
    (doc, row)
}

/// The row, its name, the name's text and its cell, in tree order.
fn nodes(doc: &Document, row: NodeId) -> Vec<NodeId> {
    let children = doc.children(row);
    vec![row, children[0], doc.children(children[0])[0], children[1]]
}

/// Each node's border box, padding origin and visibility.
fn readers(doc: &Document, row: NodeId) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let read = |node: NodeId| {
        let (border, padding) = (painted.border_box(node), painted.padding_origin(node));
        format!("{border:?} {padding:?} {}", painted.is_visible(node))
    };
    nodes(doc, row).into_iter().map(read).collect()
}

/// The scene's items overlapping the row's border box, a text as its
/// string, origin and glyph colours (its id numbers an allocation).
/// Refuses a row with no text drawn, naming the box and every text the
/// scene draws.
pub(super) fn drawn(doc: &Document, row: NodeId) -> Vec<String> {
    let painted = doc.painted().expect("painted");
    let at = painted.border_box(row).expect("the row has a box");
    let within = |item: &&vapors_scene::Item| {
        let b = item.bounds();
        b.top < at.y + at.height && b.bottom > at.y && b.left < at.x + at.width && b.right > at.x
    };
    let line = |item: &vapors_scene::Item| match item {
        vapors_scene::Item::Text { text, origin, .. } => {
            let layout = painted.text(*text);
            let colours: Vec<String> = layout.glyphs().map(|g| format!("{:?}", g.color)).collect();
            format!("Text {:?} at {origin:?} colours {colours:?}", layout.text())
        }
        other => format!("{other:?}"),
    };
    let items: Vec<vapors_scene::Item> = painted.scene().items().map(|(item, _)| item).collect();
    let lines: Vec<String> = items.iter().filter(within).map(line).collect();
    let texts: Vec<String> = items
        .iter()
        .filter(|item| matches!(item, vapors_scene::Item::Text { .. }))
        .map(|item| format!("{} bounds {:?}", line(item), item.bounds()))
        .collect();
    assert!(
        lines.iter().any(|line| line.starts_with("Text ")),
        "the row at {at:?} draws its name; the scene's texts: {texts:#?}\n{FIX}"
    );
    lines
}

pub(super) fn scroll_to_end(doc: &mut Document) {
    let scroller = doc.children(doc.body())[0];
    doc.scroll_to(scroller, [0.0, 1.0e6]);
    doc.update(VIEWPORT).expect("updates");
}

#[test]
fn a_far_row_written_after_a_paint_is_deferred_and_answers_as_with_no_row_deferred() {
    // Given, When: the far row's name written on both pages
    let ((mut full, row), (mut skip, skip_row)) = (written(false), written(true));

    // Then: deferred on the deferring page only, its readers equal
    assert!(skip.is_deferred(skip_row), "the far row is deferred; {FIX}");
    assert!(!full.is_deferred(row), "and built with no deferral; {FIX}");
    assert_eq!(
        readers(&full, row),
        readers(&skip, skip_row),
        "readers; {FIX}"
    );

    // When: both scroll to the end, which builds the row
    scroll_to_end(&mut full);
    scroll_to_end(&mut skip);

    // Then: at the same offset, built, its readers and its drawing equal
    let offset = |doc: &Document| doc.scroll_offset(doc.children(doc.body())[0]);
    assert_eq!(
        offset(&full),
        offset(&skip),
        "the same scroll offset; {FIX}"
    );
    assert!(
        !skip.is_deferred(skip_row),
        "the row in view is built; {FIX}"
    );
    assert_eq!(
        readers(&full, row),
        readers(&skip, skip_row),
        "readers in view; {FIX}"
    );
    assert_eq!(
        drawn(&full, row),
        drawn(&skip, skip_row),
        "drawing in view; {FIX}"
    );
}

/// The list with selection on or off and rows deferred, after the far
/// row's root takes the `clip` class, which refuses it as a compact row;
/// the far row.
fn far_row_clipped(selected: bool) -> (Document, NodeId) {
    let compact: fn(&mut Document) = if selected {
        |doc| doc.select_compact(true)
    } else {
        |_| {}
    };
    let (mut doc, rows) = built(true, compact);
    let row = rows[ROWS - 1];
    if selected {
        assert!(doc.is_deferred(row), "the far row is deferred first; {FIX}");
    }
    doc.toggle_classes(row, &[("clip", true)]);
    doc.update(VIEWPORT).expect("the class's update");
    (doc, row)
}

#[test]
fn a_deferred_compact_row_a_root_class_refuses_is_decided_again_as_ordinary_and_answers_as_with_selection_off()
 {
    // Given, When: a class refusing the far, deferred row, selection on
    // and off
    let ((mut ours, row), (mut theirs, their_row)) =
        (far_row_clipped(true), far_row_clipped(false));

    // Then: that row alone invalidated, ordinary and deferred again as an
    // ordinary row off screen, its readers as with selection off
    let counts = ours.compact_counts();
    assert_eq!(
        (counts.invalidated, counts.live),
        (1, ROWS - 1),
        "counts; {FIX}"
    );
    assert!(
        ours.is_deferred(row),
        "deferred again as an ordinary row; {FIX}"
    );
    assert_eq!(
        readers(&ours, row),
        readers(&theirs, their_row),
        "readers; {FIX}"
    );

    // When: both scroll to the end, which builds the row
    scroll_to_end(&mut ours);
    scroll_to_end(&mut theirs);

    // Then
    assert!(!ours.is_deferred(row), "the row in view is built; {FIX}");
    assert_eq!(
        readers(&ours, row),
        readers(&theirs, their_row),
        "readers in view; {FIX}"
    );
    assert_eq!(
        drawn(&ours, row),
        drawn(&theirs, their_row),
        "drawing in view; {FIX}"
    );
}

/// The list with selection on or off and rows deferred, after the
/// scroller takes the `tight` class, whose rule clips each row's cell:
/// a refusal through a member's style, no root's style changed.
fn members_clipped(selected: bool) -> (Document, NodeId) {
    let compact: fn(&mut Document) = if selected {
        |doc| doc.select_compact(true)
    } else {
        |_| {}
    };
    let (mut doc, rows) = built(true, compact);
    let row = rows[ROWS - 1];
    if selected {
        assert!(doc.is_deferred(row), "the far row is deferred first; {FIX}");
    }
    let scroller = doc.children(doc.body())[0];
    doc.set_attribute(scroller, "class", "scroller tight");
    doc.update(VIEWPORT).expect("the class's update");
    (doc, row)
}

#[test]
fn a_deferred_compact_row_refused_through_its_members_style_is_decided_again_as_ordinary() {
    // Given, When
    let ((ours, row), (theirs, their_row)) = (members_clipped(true), members_clipped(false));

    // Then: every row invalidated and ordinary, the far one deferred or
    // built as with selection off, its readers the same
    let counts = ours.compact_counts();
    assert_eq!(
        (counts.invalidated, counts.live),
        (ROWS, 0),
        "counts; {FIX}"
    );
    assert_eq!(
        ours.is_deferred(row),
        theirs.is_deferred(their_row),
        "deferred as with selection off; {FIX}"
    );
    assert_eq!(
        readers(&ours, row),
        readers(&theirs, their_row),
        "readers; {FIX}"
    );
}
