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

/// How a count line compares with the fixture.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Match,
    /// Each counter that differs: page, rows, key, expected and got.
    Mismatch(Vec<String>),
    /// Not comparable, and why.
    Refused(String),
}

/// The fixture at `path`, or why it is refused, naming the path and line.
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

/// How the count line `got` compares with `expected`. A differing
/// resolved counter fails; otherwise an unresolved one refuses.
pub(super) fn compare(expected: &Expected, got: &str) -> Answer {
    let (page, counts) = match parse_line(got) {
        Ok(line) => line,
        Err(why) => return Answer::Refused(format!("the count line: {why}")),
    };
    if counts.contains(&Value::Unresolved) {
        return Answer::Refused("the count line holds `unresolved`".to_owned());
    }
    let Some(wanted) = expected.get(&page) else {
        return Answer::Refused(format!(
            "the fixture has no page {} rows {}",
            page.0, page.1
        ));
    };
    let differences = differences(&page, wanted, &counts);
    if !differences.is_empty() {
        return Answer::Mismatch(differences);
    }
    unresolved_refusal(&page, wanted).map_or(Answer::Match, Answer::Refused)
}

fn differences(page: &Page, wanted: &Counts, got: &Counts) -> Vec<String> {
    let pairs = COUNTERS.iter().zip(wanted.iter().zip(got));
    pairs
        .filter_map(|(key, pair)| match pair {
            (Value::Count(want), Value::Count(have)) if want != have => Some(format!(
                "{} rows {}: {key} expected {want}, got {have}",
                page.0, page.1
            )),
            _ => None,
        })
        .collect()
}

fn unresolved_refusal(page: &Page, wanted: &Counts) -> Option<String> {
    let keys: Vec<&str> = COUNTERS
        .iter()
        .zip(wanted)
        .filter(|(_, value)| **value == Value::Unresolved)
        .map(|(key, _)| *key)
        .collect();
    (!keys.is_empty()).then(|| {
        format!(
            "{} rows {}: unresolved in the fixture: {}",
            page.0,
            page.1,
            keys.join(", ")
        )
    })
}

#[path = "compact_expected_line.rs"]
mod line;
use line::{broken_invariant, list_equal_across_sizes, parse_line};

#[path = "compact_expected_tests.rs"]
mod tests;
