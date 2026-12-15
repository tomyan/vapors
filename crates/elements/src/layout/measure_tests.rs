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
        hashed: crate::layout::ShapeHash::default(),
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
    measure_text((&mut fonts, &mut cache), scale, run, known, available)
        .0
        .width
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

/// How many lines `run` is on at `available` CSS pixels at scale 1.
fn lines(run: &InlineRun, available: f32) -> usize {
    let (mut fonts, mut cache) = (FontSystem::bundle_only(), TextCache::default());
    let layout = cache.layout(&mut fonts, 1.0, run, Some(available));
    layout.lines().count()
}

/// `text` with the bytes in `tight` at `letter_spacing`.
fn spaced(text: &str, tight: std::ops::Range<usize>, letter_spacing: f32) -> InlineRun {
    let mut run = run(text);
    run.spans.push(crate::layout::inline::InlineSpan {
        node: vapors_dom::NodeId(1),
        range: tight,
        style: TextStyle {
            letter_spacing,
            ..run.style
        },
        visible: true,
    });
    run
}

#[test]
fn lines_a_forced_break_made_measure_the_longest_of_them() {
    // Given: a line separator, which no collapse removes, and a width
    // past either line
    let run = run("Maria\u{2028}Gonzalez");
    let longest = measured(&run, 1.0, AvailableSpace::MaxContent);
    let offered = longest + 300.0;
    assert_eq!(lines(&run, offered), 2);

    // When
    let width = measured(&run, 1.0, AvailableSpace::Definite(offered));

    // Then: not the width offered, which wrapped nothing
    assert_eq!(width.to_bits(), longest.to_bits());
}

#[test]
fn text_a_negative_spacing_ends_under_its_first_line_measures_its_unbroken_width() {
    // Given: "cc" takes x back 60 px a letter, so the text ends short
    // of the line "bbbbbbbb" was wrapped off
    let tight = spaced("aaaaaaaaaa bbbbbbbb cc", 20..22, -60.0);
    let first_line = measured(&run("aaaaaaaaaa"), 1.0, AvailableSpace::MaxContent);
    let unbroken = measured(&tight, 1.0, AvailableSpace::MaxContent);
    let offered = first_line + 2.0;
    assert!(unbroken < first_line, "{unbroken} {first_line}");
    assert_eq!(lines(&tight, offered), 2);

    // When
    let width = measured(&tight, 1.0, AvailableSpace::Definite(offered));

    // Then: max-content, not its wider first line nor the width
    assert_eq!(width.to_bits(), unbroken.to_bits(), "offered {offered}");
}

#[test]
fn wrapped_text_with_negative_spacing_wider_unbroken_measures_the_width_offered() {
    // Given: a spacing that narrows the text and takes no x back
    let run = spaced("Maria Gonzalez", 0..14, -0.5);
    let (widest_word, unbroken) = intrinsic_widths(&run, 1.0);
    let offered = f32::midpoint(widest_word, unbroken);
    assert_eq!(lines(&run, offered), 2);

    // When
    let width = measured(&run, 1.0, AvailableSpace::Definite(offered));

    // Then
    assert_eq!(width.to_bits(), offered.to_bits());
}
