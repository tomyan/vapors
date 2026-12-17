//! A number or text field's box: its text, which is the box's run, and
//! the focus marks paint draws over it (3-E3c, E6a), which the run
//! holds, so they are painted with the text, in the field's scroll
//! frame when it scrolls (entry 44). Its run is centred on y in its
//! content box, as Chromium's `LayoutTextControlSingleLine` centres
//! its inner editor (entry 84), by an inner flex column of its own.

use std::rc::Rc;

use taffy::{AlignContent, AlignItems, Display, FlexDirection, FlexWrap, Style};
use vapors_dom::NodeId;

use super::boxes::{LayoutBox, Source};
use super::paint_extras::PaintExtras;

/// When `node` is a number or text field: centres its run in `style`,
/// sets `text_field`, its focus marks and its placeholder in `extras`,
/// and answers its text; `None` for another element. The marks move to
/// its run ([`mark_run`]).
pub(super) fn fill(
    source: &Source<'_>,
    node: NodeId,
    style: &mut Rc<Style>,
    extras: &mut PaintExtras,
) -> Option<String> {
    let element = source
        .arena
        .get(node, "build")
        .element()
        .filter(|element| crate::text_field::is_edited(element))?;
    extras.text_field = true;
    centre_run(Rc::make_mut(style));
    extras.text_marks = source
        .text_marks
        .as_ref()
        .filter(|(at, _)| *at == node)
        .map(|(_, marks)| marks.clone());
    let text = crate::text_field::editor_text(element);
    if text.is_empty() {
        extras.placeholder = crate::placeholder::text_of(element);
    }
    Some(text)
}

/// Lays a field's one child, its run, out as Chromium lays out its
/// inner editor: the content box's width, centred on y. The column is
/// the field's own: an author's `display` (but `none`),
/// `flex-direction`, `flex-wrap`, `align-items` or `justify-content`
/// on the input never reaches its run, as in Chromium, where they
/// apply to the input's shadow root, which holds only the editor
/// (`tests/field_text_centre.rs`).
fn centre_run(style: &mut Style) {
    if style.display == Display::None {
        return;
    }
    style.display = Display::Flex;
    style.flex_direction = FlexDirection::Column;
    style.flex_wrap = FlexWrap::NoWrap;
    style.justify_content = AlignContent::CENTER;
    style.align_items = AlignItems::STRETCH;
}

/// When box `field`, the box of `node`, is a text or number field,
/// gives its run the field's marks and names the field on it.
///
/// # Panics
/// When the field has no run: a field's text is its run, a blank one a
/// no-break space (`boxes.rs`).
pub(super) fn mark_run(boxes: &mut [LayoutBox], field: usize, node: NodeId) {
    if !boxes[field].text_field() {
        return;
    }
    let run = *boxes[field].children.first().unwrap_or_else(|| {
        panic!("field {node:?} has no run: its text, a blank one a no-break space, is its run (boxes.rs `add_element`)")
    });
    let marks = boxes[field].extras_mut().text_marks.take();
    let run = boxes[run].extras_mut();
    run.run_of_field = Some(node);
    run.text_marks = marks;
}

#[cfg(test)]
#[path = "field_box_tests.rs"]
mod tests;
