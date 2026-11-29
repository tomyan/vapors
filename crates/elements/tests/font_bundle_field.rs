//! A focused text field switched to a `monospace` its document's font
//! system does not bind (`font_checks.rs`): the update is refused, and
//! keys typed into the field afterwards reach no layout in that face
//! (the font review of 862e7c52), so they do not panic, and the next
//! update is refused again.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use support::{element, viewport};
use vapors_dom::Dom;
use vapors_elements::{Document, Modifiers};
use vapors_text::fonts::GEIST;
use vapors_text::{FontBundle, FontSystem};

#[test]
fn keys_typed_into_a_field_refused_for_its_monospace_do_not_panic() {
    // Given: a focused field, then moved to monospace, which is refused
    let fonts = FontSystem::bundle_only_with(FontBundle::new(&[GEIST]).expect("a font"));
    let mut doc = Document::new(fonts);
    let body = doc.body();
    let field = element(&mut doc, body, "input", "");
    doc.set_attribute(field, "type", "text");
    let css = "input { display: block; width: 200px; } .mono { font-family: monospace; }";
    doc.add_stylesheet("app.css", css).expect("parses");
    doc.update(viewport(400.0, 100.0))
        .expect("sans-serif updates");
    let doc = Rc::new(RefCell::new(doc));
    Document::focus(&doc, Some(field));
    doc.borrow_mut().set_attribute(field, "class", "mono");
    assert!(doc.borrow_mut().update(viewport(400.0, 100.0)).is_err());

    // When
    Document::key_pressed(&doc, "a", Modifiers::default());
    Document::character_typed(&doc, "a");

    // Then
    assert!(doc.borrow_mut().update(viewport(400.0, 100.0)).is_err());
}
