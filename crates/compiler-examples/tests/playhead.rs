//! The Wisp skill example moves the hit target with its signal.
use std::{cell::RefCell, rc::Rc};

use vapors_compiler_examples::playhead::{Playhead, PlayheadProps};
use vapors_elements::{Document, Viewport};
use vapors_signals::Signal;
use vapors_text::FontSystem;

#[test]
fn the_skill_playhead_moves_when_its_signal_changes() {
    // Given
    let doc = Rc::new(RefCell::new(Document::new(FontSystem::bundle_only())));
    let body = doc.borrow().body();
    let x = Signal::new(10.0);
    let _playhead = Playhead::mount(&doc, body, PlayheadProps { x });
    let viewport = Viewport {
        width: 200.0,
        height: 100.0,
        scale: 1.0,
    };
    doc.borrow_mut().update(viewport).expect("initial layout");
    // The default body margin places the track eight pixels from the window edge.
    let track_left = 8.0;
    let hit = |left| doc.borrow().painted().expect("layout").hit([left, 10.0]);
    let cursor = hit(track_left + 11.0).expect("cursor");
    assert_eq!(doc.borrow().attribute(cursor, "class"), Some("cursor"));

    // When
    x.set(80.0);
    doc.borrow_mut().update(viewport).expect("moved layout");

    // Then
    assert_eq!(hit(track_left + 81.0), Some(cursor));
    assert_ne!(hit(track_left + 11.0), Some(cursor));
}

#[test]
fn the_skill_shows_the_compiled_playhead_source() {
    // Given
    let guide = include_str!("../../../plugins/vapors/skills/vapors/reference/wisp.md");
    let source = include_str!("../src/playhead.wisp");

    // When
    let example = format!("`playhead.wisp`:\n\n```html\n{source}```");

    // Then
    assert!(
        guide.contains(&example),
        "sync the skill with playhead.wisp"
    );
}
