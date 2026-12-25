//! The width-free cache key and its boundaries: which answers are
//! stored under it and which asks read them back.

use super::width_free_answers::WidthFreeAnswers;
use super::width_free_page::FIX;

/// A width-free rule for a box without margins at scale 1, and an
/// input offering `room` px.
fn rule_and_input(room: f32) -> (super::width_free::Free, taffy::LayoutInput) {
    let free = super::width_free::Free::of(&taffy::Style::default(), 1.0);
    let input = taffy::LayoutInput {
        run_mode: taffy::RunMode::ComputeSize,
        available_space: taffy::Size {
            width: taffy::AvailableSpace::Definite(room),
            height: taffy::AvailableSpace::MaxContent,
        },
        ..taffy::LayoutInput::HIDDEN
    };
    (free, input)
}

/// An answer `width` px wide.
fn answer(width: f32) -> taffy::LayoutOutput {
    taffy::LayoutOutput::from_outer_size(taffy::Size {
        width,
        height: 20.0,
    })
}

#[test]
fn only_an_answer_that_left_more_than_the_fit_slack_of_its_room_is_stored_width_free() {
    // Given
    let (free, input) = rule_and_input(100.0);
    // When / Then: filling the room, or within the slack of it, may be constrained
    for (width, stored) in [
        (100.0, false),
        (100.0 - 1.0 / 128.0, false),
        (100.0 - 1.0 / 64.0, false),
        (100.0 - 1.0 / 32.0, true),
        (60.0, true),
    ] {
        assert_eq!(
            free.unconstrained(&input, &answer(width)),
            stored,
            "an answer {width} px wide in 100 px; {FIX}"
        );
    }
}

#[test]
fn a_width_free_answer_is_read_back_only_while_it_is_narrower_than_the_room() {
    // Given: an answer 60 px wide stored width-free
    let (free, at_100) = rule_and_input(100.0);
    let mut answers = WidthFreeAnswers::default();
    answers.store(&super::width_free::key(&at_100), &answer(60.0));
    // When / Then
    for (room, read) in [
        (60.0, false),
        (60.0 - 1.0 / 64.0, false),
        (60.0 + 1.0 / 64.0, true),
        (59.0, false),
        (61.0, true),
    ] {
        let (_, input) = rule_and_input(room);
        assert_eq!(
            free.lookup(&answers, &input).is_some(),
            read,
            "a 60 px answer in {room} px; {FIX}"
        );
    }
}

/// `input` asking for max-content width instead.
fn at_max_content(input: taffy::LayoutInput) -> taffy::LayoutInput {
    taffy::LayoutInput {
        available_space: taffy::Size {
            width: taffy::AvailableSpace::MaxContent,
            ..input.available_space
        },
        ..input
    }
}

#[test]
fn a_max_content_answer_and_a_definite_one_are_read_back_only_by_their_own_kind_of_ask() {
    // Given: a flex box's answers, 35 px under max-content and 10 px
    // under a definite width, as Taffy sizes it from its items' content
    // or their bases (flexbox.rs determine_container_main_size)
    let (free, at_200) = rule_and_input(200.0);
    let max_content = at_max_content(at_200);
    let mut answers = WidthFreeAnswers::default();
    answers.store(&super::width_free::key(&max_content), &answer(35.0));
    answers.store(&super::width_free::key(&at_200), &answer(10.0));
    // When
    let read = |input| free.lookup(&answers, &input).map(|o| o.size.width);
    // Then
    assert_eq!(read(max_content), Some(35.0), "max-content ask; {FIX}");
    assert_eq!(read(at_200), Some(10.0), "definite ask; {FIX}");
}

#[test]
#[should_panic(expected = "a min-content or hidden ask has no width-free key")]
fn a_min_content_ask_has_no_width_free_key() {
    // Given: a min-content ask, which Taffy keys as a definite infinite width
    let (_, at_200) = rule_and_input(200.0);
    let min_content = taffy::LayoutInput {
        available_space: taffy::Size {
            width: taffy::AvailableSpace::MinContent,
            ..at_200.available_space
        },
        ..at_200
    };
    // When / Then
    let _ = super::width_free::key(&min_content);
}
