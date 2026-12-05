//! A text box offered a width its lines fit within the slack measures
//! that width, not the slack past it; offered any definite width it
//! measures its fit-content width.

use taffy::{AvailableSpace, Size};
use vapors_text::{Align, FontSystem, LineHeight};

use super::*;
use crate::layout::TextCache;
use crate::style::{Face, TextStyle};

fn run(text: &str) -> InlineRun {
    let style = TextStyle {
        face: Face::Geist,
        size: 15.0,
        weight: 400.0,
        line_height: LineHeight::Normal,
        color: vapors_scene::Color::default(),
        letter_spacing: 0.0,
        align: Align::Start,
        italic: false,
    };
    InlineRun {
        text: text.to_owned(),
        style,
        visible: true,
        spans: Vec::new(),
    }
}

/// `run`'s width measured at `available` CSS pixels at `scale`.
fn measured(run: &InlineRun, scale: f32, available: AvailableSpace) -> f32 {
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::default());
    let known = Size {
        width: None,
        height: None,
    };
    let available = Size {
        width: available,
        height: AvailableSpace::MaxContent,
    };
    measure_text((&mut fonts, &mut cache), scale, run, known, available).width
}

#[test]
fn text_offered_a_width_just_under_its_own_measures_the_width_offered() {
    for scale in [1.0, 2.0, 2.625, 2.75, 2.8125, 3.0] {
        // Given: its max-content width, a rounding short
        let run = run("Clicked 17 times");
        let max_content = measured(&run, scale, AvailableSpace::MaxContent);
        let offered = max_content.next_down();

        // When
        let width = measured(&run, scale, AvailableSpace::Definite(offered));

        // Then
        assert_eq!(width.to_bits(), offered.to_bits(), "at {scale}");
    }
}

#[test]
fn text_wider_than_the_slack_past_its_width_measures_its_own_width() {
    // Given: min-content, where the widest word overflows the 0 offered
    let run = run("Clicked 17 times");

    // When
    let width = measured(&run, 1.0, AvailableSpace::MinContent);

    // Then: the widest word, not clamped to 0
    assert!(width > 10.0, "{width}");
}

/// The two words' min-content and max-content widths at `scale`.
fn intrinsic_widths(run: &InlineRun, scale: f32) -> (f32, f32) {
    let widest_word = measured(run, scale, AvailableSpace::MinContent);
    let unbroken = measured(run, scale, AvailableSpace::MaxContent);
    assert!(widest_word + 8.0 < unbroken, "{widest_word} {unbroken}");
    (widest_word, unbroken)
}

#[test]
fn wrapped_text_offered_more_than_its_widest_word_measures_the_width_offered() {
    for scale in [1.0, 2.0] {
        // Given: a width that holds the widest word and not both
        let run = run("Maria Gonzalez");
        let (widest_word, unbroken) = intrinsic_widths(&run, scale);
        let offered = f32::midpoint(widest_word, unbroken);

        // When
        let width = measured(&run, scale, AvailableSpace::Definite(offered));

        // Then: fit-content, not the widest wrapped line
        assert_eq!(width.to_bits(), offered.to_bits(), "at {scale}");
    }
}

#[test]
fn text_offered_less_than_its_widest_word_measures_the_widest_word() {
    for scale in [1.0, 2.0] {
        // Given
        let run = run("Maria Gonzalez");
        let (widest_word, _) = intrinsic_widths(&run, scale);

        // When
        let width = measured(&run, scale, AvailableSpace::Definite(widest_word / 2.0));

        // Then
        assert_eq!(width.to_bits(), widest_word.to_bits(), "at {scale}");
    }
}

#[test]
fn text_offered_more_than_its_unbroken_width_measures_the_unbroken_width() {
    for scale in [1.0, 2.0] {
        // Given
        let run = run("Maria Gonzalez");
        let (_, unbroken) = intrinsic_widths(&run, scale);

        // When
        let width = measured(&run, scale, AvailableSpace::Definite(unbroken + 20.0));

        // Then
        assert_eq!(width.to_bits(), unbroken.to_bits(), "at {scale}");
    }
}

#[test]
#[should_panic(expected = "a forced line break reached measured_width")]
fn text_with_a_forced_break_is_refused_where_every_break_is_taken_for_a_wrap() {
    // Given: a newline no run holds today (`white-space: normal`
    // collapses it before a run is built)
    let run = run("Maria\nGonzalez");

    // When: offered more than either line
    let _ = measured(&run, 1.0, AvailableSpace::Definite(400.0));

    // Then: refused, not measured as wrapped at 400
}

#[test]
fn text_a_negative_spacing_wraps_short_of_its_own_width_measures_no_more_than_unbroken() {
    // Given: "cc" takes x back 30 px a letter, so the run ends under a
    // width that "bbbbbbbb" passed on the way
    let mut run = run("a bbbbbbbb cc");
    let tight = TextStyle {
        letter_spacing: -30.0,
        ..run.style
    };
    run.spans.push(crate::layout::inline::InlineSpan {
        node: vapors_dom::NodeId(1),
        range: 11..13,
        style: tight,
        visible: true,
    });
    let unbroken = measured(&run, 1.0, AvailableSpace::MaxContent);
    let offered = unbroken + 12.0;

    // When
    let width = measured(&run, 1.0, AvailableSpace::Definite(offered));

    // Then: its unbroken width, not the width that wrapped it
    assert_eq!(width.to_bits(), unbroken.to_bits(), "offered {offered}");
}
