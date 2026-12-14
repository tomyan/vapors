use super::*;
use crate::style::Face;
use vapors_text::LineHeight;

fn style(weight: f32) -> TextStyle {
    TextStyle {
        face: Face::Geist,
        size: 16.0,
        weight,
        line_height: LineHeight::Normal,
        color: vapors_scene::Color::default(),
        letter_spacing: 0.0,
        align: vapors_text::Align::Start,
        italic: false,
    }
}

/// Collects `pieces`: `Text` pushes text, `Open`/`Close` bracket an
/// element (closes match the latest open).
enum Piece<'a> {
    Text(&'a str),
    Open,
    Close(u64),
}

fn collect(pieces: &[Piece<'_>]) -> Option<InlineRun> {
    let mut collector = Collector::new(style(400.0), true);
    let mut open = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => collector.push_text(text),
            Piece::Open => open.push((collector.open(), collector.position())),
            Piece::Close(id) => {
                let (slot, start) = open.pop().expect("an open element");
                let span = InlineSpan {
                    node: NodeId(*id),
                    range: start..collector.position(),
                    style: style(700.0),
                    visible: true,
                };
                collector.close(slot, span);
            }
        }
    }
    collector.finish()
}

fn ranges(run: &InlineRun) -> Vec<(u64, Range<usize>)> {
    run.spans
        .iter()
        .map(|s| (s.node.0, s.range.clone()))
        .collect()
}

#[test]
fn whitespace_collapses_across_an_element_boundary() {
    // When: `a <b> b</b> c`
    let run = collect(&[
        Piece::Text("a "),
        Piece::Open,
        Piece::Text(" b"),
        Piece::Close(1),
        Piece::Text("  c"),
    ])
    .expect("a run");

    // Then
    assert_eq!(run.text, "a b c");
    assert_eq!(ranges(&run), [(1, 2..3)]);
}

#[test]
fn leading_and_trailing_whitespace_is_dropped() {
    // When
    let run = collect(&[Piece::Text("\n   Hello,\t vapors \n")]).expect("a run");

    // Then
    assert_eq!(run.text, "Hello, vapors");
}

#[test]
fn nested_elements_are_listed_outermost_first() {
    // When: `<b>x <i>y</i></b>`
    let run = collect(&[
        Piece::Open,
        Piece::Text("x "),
        Piece::Open,
        Piece::Text("y"),
        Piece::Close(2),
        Piece::Close(1),
    ])
    .expect("a run");

    // Then
    assert_eq!(ranges(&run), [(1, 0..3), (2, 2..3)]);
}

#[test]
fn a_span_holding_the_trailing_space_ends_with_the_text() {
    // When: `a<b> </b>`
    let run = collect(&[
        Piece::Text("a"),
        Piece::Open,
        Piece::Text(" "),
        Piece::Close(1),
    ])
    .expect("a run");

    // Then
    assert_eq!(run.text, "a");
    assert_eq!(ranges(&run), [(1, 1..1)]);
}

#[test]
fn a_run_of_whitespace_only_is_no_run() {
    // Then
    assert_eq!(
        collect(&[
            Piece::Text(" \n "),
            Piece::Open,
            Piece::Text(" "),
            Piece::Close(1)
        ]),
        None
    );
}

#[test]
fn a_no_break_space_is_kept() {
    // When
    let run = collect(&[Piece::Text("a\u{a0}\u{a0}b")]).expect("a run");

    // Then
    assert_eq!(run.text, "a\u{a0}\u{a0}b");
}

#[test]
fn a_run_advances_forward_unless_a_spacing_is_negative_or_not_a_number() {
    for (spacing, forward) in [(0.0, true), (2.0, true), (-0.5, false), (f32::NAN, false)] {
        // Given: the spacing on the run, and on a span of it
        let tight = TextStyle {
            letter_spacing: spacing,
            ..style(400.0)
        };
        let mut on_run = collect(&[Piece::Text("ab")]).expect("a run");
        on_run.style = tight;
        let mut on_span =
            collect(&[Piece::Open, Piece::Text("ab"), Piece::Close(1)]).expect("a run");
        on_span.spans[0].style = tight;

        // Then
        assert_eq!(on_run.advances_forward(), forward, "{spacing} on the run");
        assert_eq!(on_span.advances_forward(), forward, "{spacing} on a span");
    }
}

/// Texts with whitespace at the start, in runs, and at the end, and
/// with characters of one to four bytes.
const TEXTS: [&str; 8] = [
    "",
    " \n\t ",
    "abcd",
    "  two  words  ",
    "\tone\ntwo\r\nthree\u{c}",
    "caf\u{e9} \u{4e16}\u{754c}  \u{1f600}",
    "\u{a0} kept \u{a0}",
    " x",
];

#[test]
fn the_room_asked_for_is_the_bytes_the_text_adds() {
    // `room` is the count push_text reserves by. This holds it to the
    // bytes the text then adds, for a run that is empty, one that ends
    // in a word, and one that ends in a space. No capacity is read: what
    // an allocator rounds a request to is its own business.
    for held in ["", "word", "word "] {
        for text in TEXTS {
            // Given
            let mut collector = Collector::new(style(400.0), true);
            collector.run.text.push_str(held);
            let blank = held.is_empty() || held.ends_with(' ');

            // When
            let counted = room(text, blank);
            collector.push_text(text);

            // Then
            let added = collector.run.text.len() - held.len();
            assert_eq!(counted, added, "{text:?} after {held:?}");
            assert!(collector.run.text.capacity() >= collector.run.text.len());
        }
    }
}

#[test]
fn a_text_is_added_with_each_run_of_whitespace_as_one_space() {
    // Given, When
    let added = |held: &str, text: &str| {
        let mut collector = Collector::new(style(400.0), true);
        collector.run.text.push_str(held);
        collector.push_text(text);
        collector.run.text
    };

    // Then
    assert_eq!(added("", "  two  words  "), "two words ");
    assert_eq!(added("word", "  two  words  "), "word two words ");
    assert_eq!(added("word ", "  two  words  "), "word two words ");
    assert_eq!(added("", "\tone\ntwo\r\nthree\u{c}"), "one two three ");
    assert_eq!(added("", "\u{a0} kept \u{a0}"), "\u{a0} kept \u{a0}");
    assert_eq!(added("word", " \n\t "), "word ");
    assert_eq!(added("", " \n\t "), "");
}

#[test]
fn a_text_that_is_mostly_whitespace_takes_room_for_what_is_kept_only() {
    // Given: a character, a megabyte of whitespace, a character
    let text = format!("x{}y", " \n".repeat(512 * 1024));
    let mut collector = Collector::new(style(400.0), true);

    // When
    collector.push_text(&text);

    // Then: three bytes kept, and no room held for the megabyte dropped
    assert_eq!(collector.run.text, "x y");
    let capacity = collector.run.text.capacity();
    assert!(capacity <= 64, "capacity {capacity} for a text of 3 bytes");
}

#[test]
fn a_text_added_to_a_run_takes_room_bounded_by_the_run_s_size() {
    // Given: a run that holds a word
    let mut collector = Collector::new(style(400.0), true);
    collector.push_text("one");

    // When: a text that is mostly whitespace is added
    collector.push_text(&format!(
        "{}two{}",
        " ".repeat(100_000),
        "\t".repeat(100_000)
    ));

    // Then
    assert_eq!(collector.run.text, "one two ");
    let capacity = collector.run.text.capacity();
    assert!(capacity <= 64, "capacity {capacity} for a text of 8 bytes");
}

#[test]
fn a_text_of_whitespace_alone_takes_no_room() {
    // Given
    let mut collector = Collector::new(style(400.0), true);

    // When
    collector.push_text(" \n\t  ");

    // Then
    assert_eq!(collector.run.text, "");
    assert_eq!(collector.run.text.capacity(), 0);
}

#[test]
fn a_second_text_adds_after_the_first_with_whitespace_collapsed_between() {
    // Given
    let mut collector = Collector::new(style(400.0), true);

    // When
    collector.push_text("one  ");
    collector.push_text("  two\nthree");

    // Then
    assert_eq!(collector.run.text, "one two three");
}
