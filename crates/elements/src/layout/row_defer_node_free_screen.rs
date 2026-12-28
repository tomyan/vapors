//! What a deferring page and a full build are held to when rows defer:
//! the items the view shows. A full build paints the rows below the
//! scroller too, which the deferring page leaves deferred.

use vapors_dom::Dom;

use super::super::VIEWPORT;
use super::{FIX, pages};
use crate::document::Document;

/// The scene's items that reach into the viewport, one line each, a
/// text written as its string and its glyphs' colours (its id numbers
/// an allocation, which the two pages need not share). Refuses a view
/// with no text: an empty comparison proves nothing.
pub(super) fn on_screen(doc: &Document) -> Vec<String> {
    let painted = doc.painted().expect("updated");
    let shown = |item: &vapors_scene::Item| {
        let at = item.bounds();
        at.bottom > 0.0 && at.top < VIEWPORT.height && at.right > 0.0 && at.left < VIEWPORT.width
    };
    let line = |item: &vapors_scene::Item| match item {
        vapors_scene::Item::Text { text, origin, ink } => {
            let layout = painted.text(*text);
            let colours: Vec<String> = layout.glyphs().map(|g| format!("{:?}", g.color)).collect();
            format!(
                "Text {:?} at {origin:?} ink {ink:?} colours {colours:?}",
                layout.text()
            )
        }
        other => format!("{other:?}"),
    };
    let items = painted.scene().items().map(|(item, _)| item);
    let lines: Vec<String> = items
        .filter(|item| shown(item))
        .map(|item| line(&item))
        .collect();
    assert!(
        !lines.is_empty(),
        "the view shows nothing to compare\n{FIX}"
    );
    lines
}

#[test]
fn the_view_tells_a_page_whose_names_changed_colour_from_one_whose_did_not() {
    // Given: two equal pages, the names on screen
    let (full, skip) = pages();
    let before = on_screen(&skip.doc.borrow());
    assert_eq!(on_screen(&full.doc.borrow()), before, "equal pages\n{FIX}");

    // When: one page's names change colour, nothing else
    skip.doc
        .borrow_mut()
        .set_attribute(skip.list, "class", "list hot");
    skip.doc.borrow_mut().update(VIEWPORT).expect("updates");

    // Then: the views differ, in text lines only, in their colours
    let (shown, changed) = (on_screen(&full.doc.borrow()), on_screen(&skip.doc.borrow()));
    let differing: Vec<_> = shown.iter().zip(&changed).filter(|(a, b)| a != b).collect();
    assert!(!differing.is_empty(), "a visible change shows\n{FIX}");
    assert_eq!(shown.len(), changed.len(), "as many items");
    for (was, now) in differing {
        let at = |line: &str| line.split(" colours ").next().map(str::to_owned);
        assert!(was.starts_with("Text "), "only texts differ: {was}");
        assert_eq!(at(was), at(now), "the same string at the same place");
    }
}
