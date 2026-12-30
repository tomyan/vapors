//! The expected compact counts of the compact-row activation proof,
//! read from the committed fixture `tests/fixtures/compact-counts.txt`
//! in its format, "compact-counts-lines/1": one line per page and size,
//! `compact-counts page=<p> rows=<n>` and the eight counters, each a
//! decimal or `unresolved`, with no comments, blank lines or header.
//! The activation gate reads the same file at the timed commit, so the
//! figures have one source.
//!
//! The figures come from the gui-bench templates and the eligibility
//! clauses, never from a count run; a figure they cannot settle is
//! written `unresolved`, which this reader refuses and never compares.
//! Each page is read after its first frame (the list's resize applied)
//! and after the pointer sweep (`-swept`), which never scrolls the list.
use std::collections::BTreeMap;
use std::path::Path;

/// The fixture, relative to this crate's manifest.
pub(super) const FIXTURE: &str = "tests/fixtures/compact-counts.txt";

/// The fixture as committed, built into the test: the gate reads the
/// same file at the timed commit, never a working tree's copy.
pub(super) const FIXTURE_TEXT: &str = include_str!("../../tests/fixtures/compact-counts.txt");

/// The counters of a line, in the order a line holds them.
pub(super) const COUNTERS: [&str; 8] = [
    "instances",
    "mounted",
    "refused_mount",
    "refused_style",
    "invalidated",
    "materialised_by_mutation",
    "late_refusals",
    "live",
];

/// The pages whose `live` must be above 0: their rows mount compact.
const SELECTING: [&str; 2] = ["dashboard", "list"];

/// One counter's figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Value {
    Count(u64),
    /// The templates and clauses do not settle it.
    Unresolved,
}

/// A line's page (with `-swept` when after the sweep) and data size.
pub(super) type Page = (String, u64);

/// The counters of a line, in [`COUNTERS`] order.
pub(super) type Counts = [Value; 8];

/// The fixture's lines, by page and size.
pub(super) type Expected = BTreeMap<Page, Counts>;

/// How a count line, or a run's lines, compare with the fixture.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Match,
    /// Each counter that differs (page, rows, key, expected and got),
    /// and each invariant a count line breaks.
    Mismatch(Vec<String>),
    /// Not comparable, and why.
    Refused(String),
}

/// The fixture at `path`, or why it is refused, naming the path and
/// line: the reader for a fixture read from disk, as the gate reads one
/// from a commit.
pub(super) fn load(path: &Path) -> Result<Expected, String> {
    let origin = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|error| {
        format!("{origin}: the expected-counts fixture cannot be read: {error}")
    })?;
    parse(&text, &origin)
}

/// The fixture `text`, named `origin` in refusals: every line parsed,
/// no page and size twice, and each line within the invariants no
/// correct build can break.
pub(super) fn parse(text: &str, origin: &str) -> Result<Expected, String> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    let mut expected = Expected::new();
    for (at, line) in body.split('\n').enumerate() {
        let where_ = format!("{origin}:{}", at + 1);
        let (page, counts) = parse_line(line).map_err(|why| format!("{where_}: {why}"))?;
        if let Some(broken) = broken_invariant(&page.0, &counts) {
            return Err(format!(
                "{where_}: no correct build gives this line: {broken}"
            ));
        }
        if expected.insert(page.clone(), counts).is_some() {
            return Err(format!(
                "{where_}: page {} rows {} appears twice",
                page.0, page.1
            ));
        }
    }
    list_equal_across_sizes(&expected).map_err(|why| format!("{origin}: {why}"))?;
    Ok(expected)
}

#[path = "compact_expected_line.rs"]
mod line;
use line::{broken_invariant, list_equal_across_sizes, parse_line};

#[path = "compact_expected_compare.rs"]
mod compare;
pub(super) use compare::{compare, compare_all};

#[path = "compact_expected_tests.rs"]
mod tests;
