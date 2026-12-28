//! The diagnostic lines `vapors-microbench` prints after its scenarios'
//! (`crates/perf/src/microbench_search.rs`): [`LEAD`], a name, orders,
//! runs, then the instruction median, minimum and maximum. `cargo xtask
//! microbench` prints each as it was read and judges nothing by it. The
//! fixture `crates/perf/tests/fixtures/microbench-diagnostic-line.txt`,
//! which vapors-perf's own test also holds, is read in the tests here.

/// What a diagnostic line begins with.
pub const LEAD: &str = "microbench-diagnostic ";

/// The diagnostic every process built from this tree prints once.
const SEARCH: &str = "name=renamed_search";

/// The fields after [`LEAD`], in order; all but the name are counts.
const FIELDS: [&str; 6] = [
    "name",
    "orders",
    "runs",
    "instructions_median",
    "instructions_min",
    "instructions_max",
];

/// Every diagnostic line of `output`, in order, as printed.
///
/// # Errors
/// A diagnostic line whose fields are not [`FIELDS`] in order with counts
/// for values, naming it and why.
pub fn diagnostics(output: &str) -> Result<Vec<&str>, String> {
    output
        .lines()
        .filter(|line| line.starts_with(LEAD))
        .map(|line| read(line).map(|()| line))
        .collect()
}

/// Refuses `found`, one process's diagnostic lines, unless exactly one
/// is the renamed scenario's search.
///
/// # Errors
/// No such line or several, saying how many.
pub fn one_search(found: &[&str]) -> Result<(), String> {
    let searches = found
        .iter()
        .filter(|line| line[LEAD.len()..].split(' ').next() == Some(SEARCH))
        .count();
    if searches == 1 {
        return Ok(());
    }
    Err(format!(
        "vapors-microbench printed {searches} `{LEAD}{SEARCH}` lines, not 1; fix: \
         crates/perf/src/microbench_main.rs prints the search's line once, after the scenarios'"
    ))
}

fn read(text: &str) -> Result<(), String> {
    let fields: Vec<&str> = text[LEAD.len()..].split(' ').collect();
    if fields.len() != FIELDS.len() {
        let why = format!("has {} fields, not {}", fields.len(), FIELDS.len());
        return Err(refusal(text, &why));
    }
    FIELDS
        .iter()
        .zip(fields)
        .try_for_each(|(want, field)| field_reads(text, want, field))
}

fn field_reads(text: &str, want: &str, field: &str) -> Result<(), String> {
    match field.split_once('=') {
        Some((key, value)) if key == want && (key == "name" || value.parse::<u64>().is_ok()) => {
            Ok(())
        }
        _ => Err(refusal(
            text,
            &format!("has {field:?} where {want} belongs"),
        )),
    }
}

fn refusal(text: &str, why: &str) -> String {
    format!(
        "a microbench diagnostic line {why}: {text:?}; fix vapors-microbench's output and this \
         reader together, as the fixture both read shows \
         (crates/perf/tests/fixtures/microbench-diagnostic-line.txt)"
    )
}

#[cfg(test)]
#[path = "microbench_diagnostic_tests.rs"]
mod tests;
