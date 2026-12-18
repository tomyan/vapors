//! The line `vapors-microbench` prints for each scenario, which `cargo
//! xtask microbench` reads: `microbench` then `key=value` fields, the
//! scenario's name first, its 13 work counts last. The fixture
//! `tests/fixtures/microbench-line.txt` holds one; this crate's test and
//! xtask's parser test both read it, so the format has one answer.

use crate::microbench_run::Measured;
use crate::stats::{median_count, nearest_rank};

/// The line for `measured`.
///
/// # Errors
/// `measured` kept no runs.
pub fn line(measured: &Measured) -> Result<String, String> {
    let none = || format!("{} kept no runs", measured.scenario.name());
    let instructions = &measured.instructions;
    let median = median_count(instructions).ok_or_else(none)?;
    let low = instructions.iter().min().ok_or_else(none)?;
    let high = instructions.iter().max().ok_or_else(none)?;
    let wall_median = nearest_rank(&measured.wall, 50).ok_or_else(none)?;
    let wall_p95 = nearest_rank(&measured.wall, 95).ok_or_else(none)?;
    let work: Vec<String> = measured
        .work
        .named()
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    Ok(format!(
        "microbench scenario={} orders={} runs={} instructions_median={median} \
         instructions_min={low} instructions_max={high} wall_us_median={} wall_us_p95={} {}",
        measured.scenario.name(),
        measured.orders,
        instructions.len(),
        wall_median.as_micros(),
        wall_p95.as_micros(),
        work.join(" ")
    ))
}

#[cfg(test)]
#[path = "microbench_line_tests.rs"]
mod tests;
