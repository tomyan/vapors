//! What tells one box's width-free answers apart: the asks Taffy's
//! cache tells apart (taffy cache.rs `CacheKey`, `CacheMode`), less the
//! parent size, and min-content apart from an infinite definite width.

use taffy::{
    AvailableSpace, CollapsibleMarginSet, LayoutInput, LayoutOutput, Line, RequestedAxis, RunMode,
    Size, SizingMode,
};

use super::width_free_answers::WidthFreeAnswers;
use super::width_free_page::FIX;

/// A size query offering 100 px by max-content, on both axes.
fn ask() -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: SizingMode::InherentSize,
        axis: RequestedAxis::Both,
        available_space: Size {
            width: AvailableSpace::Definite(100.0),
            height: AvailableSpace::MaxContent,
        },
        ..LayoutInput::HIDDEN
    }
}

fn answer(width: f32) -> LayoutOutput {
    LayoutOutput::from_outer_size(Size {
        width,
        height: 20.0,
    })
}

/// The width `answers` gives for `input`, if any.
fn read(answers: &WidthFreeAnswers, input: &LayoutInput) -> Option<f32> {
    answers.get(input).map(|output| output.size.width)
}

/// `ask()` changed by `change`.
fn asked(change: impl Fn(&mut LayoutInput)) -> LayoutInput {
    let mut input = ask();
    change(&mut input);
    input
}

/// One way an ask differs from `ask()`, by name.
type Change = (&'static str, fn(&mut LayoutInput));

const DIFFERENCES: [Change; 7] = [
    ("a known width", |i| i.known_dimensions.width = Some(100.0)),
    ("max-content width", |i| {
        i.available_space.width = AvailableSpace::MaxContent;
    }),
    ("min-content width", |i| {
        i.available_space.width = AvailableSpace::MinContent;
    }),
    ("another height space", |i| {
        i.available_space.height = AvailableSpace::Definite(20.0);
    }),
    ("content sizing", |i| {
        i.sizing_mode = SizingMode::ContentSize;
    }),
    ("a collapsible start margin", |i| {
        i.vertical_margins_are_collapsible = Line {
            start: true,
            end: false,
        }
    }),
    ("a collapsible end margin", |i| {
        i.vertical_margins_are_collapsible = Line {
            start: false,
            end: true,
        }
    }),
];

#[test]
fn a_size_is_read_back_only_by_an_ask_taffy_would_answer_from_it() {
    for run_mode in [RunMode::ComputeSize, RunMode::PerformLayout] {
        // Given
        let mut answers = WidthFreeAnswers::default();
        let held = asked(|i| i.run_mode = run_mode);
        answers.store(&held, &answer(60.0));
        // When / Then
        assert_eq!(
            read(&answers, &held),
            Some(60.0),
            "{run_mode:?}, the same ask; {FIX}"
        );
        for (what, change) in DIFFERENCES {
            let other = asked(|i| {
                i.run_mode = run_mode;
                change(i);
            });
            assert_eq!(read(&answers, &other), None, "{run_mode:?}, {what}; {FIX}");
        }
    }
}

#[test]
fn a_final_layout_and_a_size_are_read_back_only_by_their_own_kind_of_ask() {
    // Given: a size held, then a final layout of the same ask
    let mut answers = WidthFreeAnswers::default();
    answers.store(&ask(), &answer(60.0));
    let layout = asked(|i| i.run_mode = RunMode::PerformLayout);
    answers.store(&layout, &answer(70.0));
    let one_axis = asked(|i| {
        i.run_mode = RunMode::PerformLayout;
        i.axis = RequestedAxis::Horizontal;
    });
    // When / Then: a layout answers only its own axis
    assert_eq!(read(&answers, &ask()), Some(60.0), "the size; {FIX}");
    assert_eq!(read(&answers, &layout), Some(70.0), "the layout; {FIX}");
    assert_eq!(
        read(&answers, &one_axis),
        None,
        "a layout on one axis; {FIX}"
    );
}

#[test]
fn a_size_measured_on_both_axes_answers_either_and_one_on_one_axis_only_it() {
    // Given
    let mut answers = WidthFreeAnswers::default();
    let horizontal = asked(|i| i.axis = RequestedAxis::Horizontal);
    let vertical = asked(|i| i.axis = RequestedAxis::Vertical);
    answers.store(&horizontal, &answer(60.0));
    // When / Then
    assert_eq!(
        read(&answers, &vertical),
        None,
        "vertical from horizontal; {FIX}"
    );
    assert_eq!(read(&answers, &ask()), None, "both from horizontal; {FIX}");
    answers.store(&ask(), &answer(50.0));
    assert_eq!(
        read(&answers, &vertical),
        Some(50.0),
        "vertical from both; {FIX}"
    );
}

#[test]
fn a_known_width_is_answered_whatever_width_is_offered_beside_it_but_not_when_indefinite() {
    // Given: Taffy keys a known dimension alone (cache.rs mixed_cache_key)
    let mut answers = WidthFreeAnswers::default();
    answers.store(
        &asked(|i| i.known_dimensions.width = Some(60.0)),
        &answer(60.0),
    );
    // When
    let at_max_content = asked(|i| {
        i.known_dimensions.width = Some(60.0);
        i.available_space.width = AvailableSpace::MaxContent;
    });
    let indefinite = asked(|i| {
        i.known_dimensions.width = Some(60.0);
        i.known_dimensions_are_definite.width = false;
    });
    // Then: but not one known as indefinite
    assert_eq!(read(&answers, &at_max_content), Some(60.0), "{FIX}");
    assert_eq!(read(&answers, &indefinite), None, "indefinite; {FIX}");
}

/// A way an answer's margins collapse with its parent's.
type Collapse = fn(&mut LayoutOutput);

#[test]
fn a_size_whose_margins_collapse_is_not_held() {
    let collapsing: [(&str, Collapse); 3] = [
        ("collapsing through", |o| {
            o.margins_can_collapse_through = true;
        }),
        ("a top margin", |o| {
            o.top_margin = CollapsibleMarginSet::from_margin(5.0);
        }),
        ("a bottom margin", |o| {
            o.bottom_margin = CollapsibleMarginSet::from_margin(5.0);
        }),
    ];
    for (what, collapse) in collapsing {
        // Given
        let mut answers = WidthFreeAnswers::default();
        let mut output = answer(60.0);
        collapse(&mut output);
        // When
        answers.store(&ask(), &output);
        // Then
        assert_eq!(read(&answers, &ask()), None, "{what}; {FIX}");
    }
}

/// `ask()` offering `height` px of height.
fn tall(height: f32) -> LayoutInput {
    asked(|i| i.available_space.height = AvailableSpace::Definite(height))
}

#[test]
fn a_size_stored_again_replaces_its_own() {
    // Given
    let mut answers = WidthFreeAnswers::default();
    answers.store(&tall(10.0), &answer(10.0));
    // When
    answers.store(&tall(10.0), &answer(11.0));
    // Then
    assert_eq!(read(&answers, &tall(10.0)), Some(11.0), "{FIX}");
}

#[test]
fn a_third_size_takes_the_oldest_slot() {
    // Given
    let mut answers = WidthFreeAnswers::default();
    answers.store(&tall(10.0), &answer(10.0));
    // When: two more
    answers.store(&tall(20.0), &answer(20.0));
    answers.store(&tall(30.0), &answer(30.0));
    // Then
    let held = [10.0, 20.0, 30.0].map(|h| read(&answers, &tall(h)));
    assert_eq!(held, [None, Some(20.0), Some(30.0)], "{FIX}");
}
