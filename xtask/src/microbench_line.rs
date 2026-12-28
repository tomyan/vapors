//! Reading the lines `vapors-microbench` prints
//! (`crates/perf/src/microbench_line.rs`): `microbench`, then
//! `scenario=`, `orders=`, `runs=`, the instruction median, minimum and
//! maximum, the wall median and 95th percentile, then the scenario's work
//! counts. The fixture `crates/perf/tests/fixtures/microbench-line.txt`,
//! which vapors-perf's own test also holds, is read in the tests here.

/// The fields every line starts with, after `microbench`, in order.
const FIXED: [&str; 8] = [
    "scenario",
    "orders",
    "runs",
    "instructions_median",
    "instructions_min",
    "instructions_max",
    "wall_us_median",
    "wall_us_p95",
];

/// Whether `line` is a diagnostic's (`microbench_diagnostic.rs`).
fn is_diagnostic(line: &str) -> bool {
    line.starts_with(super::diagnostic::LEAD)
}

/// One scenario's line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The scenario's name.
    pub scenario: String,
    /// The dashboard's orders.
    pub orders: u64,
    /// Kept runs.
    pub runs: u64,
    /// Median, minimum and maximum instructions of the kept runs.
    pub instructions: [u64; 3],
    /// Median and 95th percentile wall time, in microseconds.
    pub wall_us: [u64; 2],
    /// The work counts, by name, in the line's order.
    pub work: Vec<(String, u64)>,
}

/// Every `microbench` line of `output`, in order. Diagnostic lines are
/// left to `microbench_diagnostic.rs`, and lines that do not begin
/// `microbench` (build notes, warnings) are passed over.
///
/// # Errors
/// A `microbench` line that does not read as one, or a line that begins
/// `microbench` and is neither kind, naming it and why.
pub fn lines(output: &str) -> Result<Vec<Line>, String> {
    output
        .lines()
        .filter(|line| line.starts_with("microbench") && !is_diagnostic(line))
        .map(line)
        .collect()
}

/// `lines` when each ran on `orders` orders with `runs` kept runs.
///
/// # Errors
/// A line with other orders or runs: the binary did not run what it was
/// asked to, naming the line's scenario and both values.
pub fn as_asked(lines: Vec<Line>, orders: u64, runs: u64) -> Result<Vec<Line>, String> {
    if let Some(odd) = lines.iter().find(|l| l.orders != orders || l.runs != runs) {
        return Err(format!(
            "a microbench line for {} ran {} orders and {} runs, not the {orders} and {runs} asked \
             for; fix: the binary given must take `<orders> <runs>` (vapors-microbench)",
            odd.scenario, odd.orders, odd.runs
        ));
    }
    Ok(lines)
}

/// The [`Line`] `text` holds.
///
/// # Errors
/// A field missing, out of order, not `key=value`, or with a value that
/// is not a count (but the scenario's), naming the line.
pub fn line(text: &str) -> Result<Line, String> {
    if !text.starts_with("microbench ") {
        return Err(refusal(
            text,
            "begins with neither `microbench ` nor a diagnostic's lead",
        ));
    }
    let pairs = pairs(text)?;
    let fixed = fixed(text, &pairs)?;
    let count = |value: &str| count(text, value);
    let work = pairs[FIXED.len()..]
        .iter()
        .map(|(key, value)| Ok(((*key).to_owned(), count(value)?)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Line {
        scenario: fixed[0].to_owned(),
        orders: count(fixed[1])?,
        runs: count(fixed[2])?,
        instructions: [count(fixed[3])?, count(fixed[4])?, count(fixed[5])?],
        wall_us: [count(fixed[6])?, count(fixed[7])?],
        work,
    })
}

/// The refusal of `text`, saying `why`.
fn refusal(text: &str, why: &str) -> String {
    format!(
        "a microbench line {why}: {text:?}; fix vapors-microbench's output and this reader \
         together, as the fixture both read shows (crates/perf/tests/fixtures/microbench-line.txt)"
    )
}

/// The `key=value` fields after `microbench`.
fn pairs(text: &str) -> Result<Vec<(&str, &str)>, String> {
    text.split(' ')
        .skip(1)
        .map(|field| {
            field
                .split_once('=')
                .ok_or_else(|| refusal(text, &format!("has a field without `=` ({field})")))
        })
        .collect()
}

/// The values of [`FIXED`], each where it belongs.
fn fixed<'a>(text: &str, pairs: &[(&str, &'a str)]) -> Result<Vec<&'a str>, String> {
    FIXED
        .iter()
        .enumerate()
        .map(|(at, want)| match pairs.get(at) {
            Some((key, value)) if key == want => Ok(*value),
            Some((key, _)) => Err(refusal(text, &format!("has {key} where {want} belongs"))),
            None => Err(refusal(text, &format!("ends before {want}"))),
        })
        .collect()
}

fn count(text: &str, value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| refusal(text, &format!("has {value:?} for a count")))
}

#[cfg(test)]
#[path = "microbench_line_tests.rs"]
mod tests;
