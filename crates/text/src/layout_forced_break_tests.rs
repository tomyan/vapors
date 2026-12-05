//! A break the text forces is told from one the width caused.

use super::*;
use crate::{Family, FontSystem, LayoutOptions, Style};

fn layout(text: &str, width: Option<f32>) -> Layout {
    let mut system = FontSystem::bundle_only();
    let options = LayoutOptions {
        width,
        ..LayoutOptions::default()
    };
    Layout::new(
        &mut system,
        text,
        &Style::new(Family::Geist, 16.0),
        &options,
    )
}

#[test]
fn each_forced_break_character_is_a_forced_break() {
    for text in ["one\ntwo", "one\rtwo", "one\u{2028}two", "one\u{2029}two"] {
        // When
        let layout = layout(text, None);

        // Then
        assert_eq!(layout.lines().count(), 2, "{text:?}");
        assert!(layout.has_forced_break(), "{text:?}");
    }
}

#[test]
fn a_line_the_width_wrapped_has_no_forced_break() {
    // When: too narrow for both words
    let layout = layout("one two", Some(30.0));

    // Then
    assert_eq!(layout.lines().count(), 2);
    assert!(!layout.has_forced_break());
}
