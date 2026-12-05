//! `tracking_viewport_reads` (`src/viewport_reads.rs`): whether the
//! work it ran read the viewport size, through a `@media` size,
//! aspect-ratio or orientation feature, whatever it answered, or a `vw`
//! or `vh` length; and how scopes nest.

use crate::support;

use support::cascade_media::{RED, color_under};
use support::env;
use support::value_length::context;
use vapors_css::cascade::tracking_viewport_reads;
use vapors_css::value::parse_length_text;

/// Whether computing `.card`'s colour under `src` at 800 by 600 read
/// the viewport size, and whether the rule applied.
fn read_under(src: &str) -> (bool, bool) {
    let (color, read) = tracking_viewport_reads(|| color_under(src, &env()));
    (read, color == RED)
}

/// Whether resolving `text` to px read the viewport size.
fn read_resolving(text: &str) -> bool {
    let length = parse_length_text(text).expect("parses");
    tracking_viewport_reads(|| length.to_px(&context()).expect("resolves")).1
}

#[test]
fn a_size_condition_is_a_read_whether_it_holds_or_not() {
    for (query, applies) in [
        ("(min-width: 500px)", true),
        ("(min-width: 900px)", false),
        ("(max-height: 700px)", true),
        ("(max-height: 100px)", false),
        ("(orientation: landscape)", true),
        ("(orientation: portrait)", false),
        ("(min-aspect-ratio: 1/1)", true),
        ("(min-aspect-ratio: 2/1)", false),
        ("not screen and (min-width: 900px)", true),
    ] {
        let src = format!("@media {query} {{ .card {{ color: red; }} }}");
        assert_eq!(read_under(&src), (true, applies), "{query}");
    }
}

#[test]
fn a_condition_on_something_else_is_not_a_read() {
    for (query, applies) in [
        ("(min-resolution: 2dppx)", false),
        ("(max-resolution: 2dppx)", true),
        ("(pointer: fine)", true),
        ("(hover: none)", false),
        ("(prefers-color-scheme: dark)", false),
        ("(prefers-reduced-motion: reduce)", false),
        ("screen", true),
        ("print", false),
    ] {
        let src = format!("@media {query} {{ .card {{ color: red; }} }}");
        assert_eq!(read_under(&src), (false, applies), "{query}");
    }
}

#[test]
fn a_sheet_with_no_condition_and_px_lengths_is_not_a_read() {
    let src = ".card { color: red; width: 10px; margin-left: 2em; }";
    assert_eq!(read_under(src), (false, true));
}

#[test]
fn a_rule_the_element_is_never_tested_against_is_not_a_read() {
    // `.other` is in no bucket of `div.card`
    let src = "@media (min-width: 900px) { .other { color: red; } }";
    assert_eq!(read_under(src), (false, false));
}

#[test]
fn a_vw_or_vh_length_in_a_declaration_is_a_read() {
    for declaration in [
        "width: 10vw",
        "height: 10vh",
        "--gap: 2vw; width: var(--gap)",
    ] {
        let src = format!(".card {{ color: red; {declaration}; }}");
        assert_eq!(read_under(&src), (true, true), "{declaration}");
    }
}

#[test]
fn only_vw_and_vh_lengths_read_the_viewport_when_resolved() {
    for (text, read) in [
        ("10vw", true),
        ("10vh", true),
        ("0vw", true),
        ("10px", false),
        ("2em", false),
        ("2rem", false),
        ("2ch", false),
        ("50%", false),
        ("0", false),
    ] {
        assert_eq!(read_resolving(text), read, "{text}");
    }
}

#[test]
fn a_resolved_length_is_what_it_was_without_tracking() {
    let length = parse_length_text("10vw").expect("parses");
    let (tracked, _) = tracking_viewport_reads(|| length.to_px(&context()));
    assert_eq!(tracked, length.to_px(&context()));
}

#[test]
fn an_inner_scopes_read_is_the_outer_scopes_too() {
    let ((inner, ()), outer) = tracking_viewport_reads(|| {
        let inner = tracking_viewport_reads(|| read_resolving("10vw")).0;
        (inner, ())
    });
    assert!(inner && outer, "inner {inner}, outer {outer}");
}

#[test]
fn an_outer_scopes_read_is_not_a_later_inner_scopes() {
    let ((before, after), outer) = tracking_viewport_reads(|| {
        let before = tracking_viewport_reads(|| ()).1;
        let _ = parse_length_text("10vw").expect("parses").to_px(&context());
        let after = tracking_viewport_reads(|| ()).1;
        (before, after)
    });
    assert_eq!((before, after, outer), (false, false, true));
}

#[test]
fn an_inner_scope_that_reads_nothing_leaves_the_outer_as_it_was() {
    let (_, read_before_inner) = tracking_viewport_reads(|| {
        let _ = parse_length_text("10vh").expect("parses").to_px(&context());
        tracking_viewport_reads(|| ())
    });
    let (_, nothing_read) = tracking_viewport_reads(|| tracking_viewport_reads(|| ()));
    assert_eq!((read_before_inner, nothing_read), (true, false));
}

#[test]
fn a_read_outside_any_scope_is_not_the_next_scopes() {
    // Given
    let _ = parse_length_text("10vw").expect("parses").to_px(&context());

    // When
    let ((), read) = tracking_viewport_reads(|| ());

    // Then
    assert!(!read);
}

#[test]
fn an_inner_scope_that_unwinds_leaves_the_outer_scopes_read() {
    // Given: the outer scope reads; an inner scope that reads nothing
    // panics, and the outer catches it
    let (unwound, read) = tracking_viewport_reads(|| {
        let _ = parse_length_text("10vw").expect("parses").to_px(&context());
        std::panic::catch_unwind(|| tracking_viewport_reads(|| panic!("in the inner scope")))
    });

    // Then: the inner scope gave the outer its flag back as it unwound
    assert!(unwound.is_err());
    assert!(read);
}

#[test]
fn an_inner_scope_that_reads_and_unwinds_is_the_outer_scopes_read() {
    let (unwound, read) = tracking_viewport_reads(|| {
        std::panic::catch_unwind(|| {
            tracking_viewport_reads(|| {
                let _ = parse_length_text("10vh").expect("parses").to_px(&context());
                panic!("after the read");
            })
        })
    });
    assert!(unwound.is_err());
    assert!(read);
}
