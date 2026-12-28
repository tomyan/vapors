//! The search for the renamed scenario's row, counted apart from the
//! scenario (`docs/perf/microbench.md`, layer 2): the scenario finds its
//! row while it prepares, and `vapors-microbench` prints this search's
//! instructions on a line of its own, [`LEAD`] first, which `cargo xtask
//! microbench` reads, prints and judges nothing by. The fixture
//! `tests/fixtures/microbench-diagnostic-line.txt` holds one; xtask's
//! parser test reads it too.
use vapors_gui_bench_app::microbench::Search;

use crate::instructions::InstructionCounter;
use crate::stats::median_count;

/// What a diagnostic line starts with: not `microbench `, which starts a
/// judged scenario's line.
pub const LEAD: &str = "microbench-diagnostic";

/// The search's kept runs.
#[derive(Debug)]
pub struct Searched {
    /// The dashboard's order count.
    pub orders: usize,
    /// Instructions of each kept run's search.
    pub instructions: Vec<u64>,
}

/// Runs the search on `orders` orders `warmup` times unkept, then `runs`
/// times kept, each on a fresh dashboard, which is dropped after the
/// count. No test holds this: a counter cannot be made without perf
/// events, so only the line is tested.
///
/// # Errors
/// A counter read fails.
pub fn measure_search(
    counter: &mut InstructionCounter,
    orders: usize,
    (warmup, runs): (usize, usize),
) -> Result<Searched, String> {
    let mut instructions = Vec::with_capacity(runs);
    for at in 0..warmup + runs {
        let search = Search::prepare(orders);
        let before = counter.read()?;
        std::hint::black_box(search.act());
        let after = counter.read()?;
        drop(search);
        if at >= warmup {
            instructions.push(after - before);
        }
    }
    Ok(Searched {
        orders,
        instructions,
    })
}

/// The line for `searched`.
///
/// # Errors
/// `searched` kept no runs.
pub fn search_line(searched: &Searched) -> Result<String, String> {
    let none = || "the renamed scenario's search kept no runs".to_owned();
    let instructions = &searched.instructions;
    let median = median_count(instructions).ok_or_else(none)?;
    let low = instructions.iter().min().ok_or_else(none)?;
    let high = instructions.iter().max().ok_or_else(none)?;
    Ok(format!(
        "{LEAD} name=renamed_search orders={} runs={} instructions_median={median} \
         instructions_min={low} instructions_max={high}",
        searched.orders,
        instructions.len(),
    ))
}

#[cfg(test)]
#[path = "microbench_search_tests.rs"]
mod tests;
