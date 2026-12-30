//! A count line, or a whole run's lines, compared with the fixture
//! (`compact_expected.rs`): a differing counter or a broken invariant
//! fails; otherwise a figure the fixture leaves unresolved, a page it
//! lacks, or a page the run lacks refuses.
use super::{Answer, COUNTERS, Counts, Expected, Page, Value};
use super::{broken_invariant, list_equal_across_sizes, parse_line};

/// How the count line `got` compares with `expected`.
pub(in super::super) fn compare(expected: &Expected, got: &str) -> Answer {
    match count_line(got) {
        Ok((page, counts)) => {
            let (failures, refusal) = judge(expected, &page, &counts);
            verdict(failures, refusal.as_slice())
        }
        Err(why) => Answer::Refused(format!("the count line: {why}")),
    }
}

/// How the run `run` (one count line per page and size, named `origin`)
/// compares with `expected`: as [`compare`] for each line, and refused
/// when it lists a page twice or lacks one the fixture holds.
pub(in super::super) fn compare_all(expected: &Expected, run: &str, origin: &str) -> Answer {
    let got = match count_lines(run, origin) {
        Ok(got) => got,
        Err(why) => return Answer::Refused(why),
    };
    let (mut failures, mut refusals) = (Vec::new(), Vec::new());
    for (page, counts) in &got {
        let (failed, refusal) = judge(expected, page, counts);
        failures.extend(failed);
        refusals.extend(refusal);
    }
    let missing: Vec<&Page> = expected
        .keys()
        .filter(|page| !got.contains_key(*page))
        .collect();
    if !missing.is_empty() {
        refusals.push(format!("{origin}: the run lacks {missing:?}"));
    }
    if let Err(why) = list_equal_across_sizes(&got) {
        failures.push(format!("{origin}: {why}"));
    }
    verdict(failures, &refusals)
}

/// A count line: a fixture line whose every counter is a count.
fn count_line(line: &str) -> Result<(Page, Counts), String> {
    let (page, counts) = parse_line(line)?;
    if counts.contains(&Value::Unresolved) {
        return Err("a count line holds `unresolved`".to_owned());
    }
    Ok((page, counts))
}

fn count_lines(run: &str, origin: &str) -> Result<Expected, String> {
    let mut got = Expected::new();
    for (at, line) in run
        .strip_suffix('\n')
        .unwrap_or(run)
        .split('\n')
        .enumerate()
    {
        let where_ = format!("{origin}:{}", at + 1);
        let (page, counts) = count_line(line).map_err(|why| format!("{where_}: {why}"))?;
        if got.insert(page.clone(), counts).is_some() {
            return Err(format!(
                "{where_}: page {} rows {} appears twice",
                page.0, page.1
            ));
        }
    }
    Ok(got)
}

/// The failures of one count line, and its refusal.
fn judge(expected: &Expected, page: &Page, got: &Counts) -> (Vec<String>, Option<String>) {
    let mut failures = Vec::new();
    if let Some(broken) = broken_invariant(&page.0, got) {
        failures.push(format!("{} rows {}: {broken}", page.0, page.1));
    }
    let Some(wanted) = expected.get(page) else {
        let refusal = format!("the fixture has no page {} rows {}", page.0, page.1);
        return (failures, Some(refusal));
    };
    failures.extend(differences(page, wanted, got));
    (failures, unresolved_refusal(page, wanted))
}

fn verdict(failures: Vec<String>, refusals: &[String]) -> Answer {
    if !failures.is_empty() {
        return Answer::Mismatch(failures);
    }
    if !refusals.is_empty() {
        return Answer::Refused(refusals.join("; "));
    }
    Answer::Match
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
        let keys = keys.join(", ");
        format!(
            "{} rows {}: unresolved in the fixture: {keys}",
            page.0, page.1
        )
    })
}
