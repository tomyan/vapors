//! The rounds of `cargo xtask microbench`: [`ROUNDS`] processes per side,
//! base and tree alternating, the first of each round swapped every round
//! so neither side always runs first. Plain, each process runs as a step
//! (xtask's nice 10); with `--timing`, pinned and watched on the reserved
//! CPU (`microbench_watch.rs`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::cpu::Reservation;
use super::diagnostic::{diagnostics, one_search};
use super::line::{Line, as_asked, lines};
use super::timing::Process;
use super::watch::{Watched, run_pinned};
use crate::command;
use crate::steps::Step;

/// The orders the scenarios run on: the benchmark's 3000, as
/// gui-bench-app's tests name it (`tests/gpu_filter_band_pixels.rs`).
const ORDERS: u64 = 3000;
/// Kept runs per scenario in each process.
const RUNS: u64 = 15;
/// Processes per side.
pub(super) const ROUNDS: usize = 4;

/// One process's five scenarios: the slowest of 48 measured took 40.8 s,
/// under load (2026-12-18, docs/perf/microbench.md, "Layer 2 cost").
pub(super) const RUN_DEADLINE: Duration = Duration::from_mins(3);

/// Every process of both sides, in the order they ran; pinned to `at`
/// when given.
///
/// # Errors
/// A process fails, or its output does not read as asked.
pub fn rounds(
    exes: &[(&'static str, PathBuf); 2],
    at: Option<Reservation>,
) -> Result<Vec<Process>, String> {
    let mut processes = Vec::with_capacity(2 * ROUNDS);
    for round in 0..ROUNDS {
        let order = if round % 2 == 0 { [0, 1] } else { [1, 0] };
        for side in order {
            let (name, exe) = &exes[side];
            let (lines, watched) = run_side(name, exe, round, at)?;
            processes.push(Process {
                side: name,
                round,
                lines,
                watched,
            });
        }
    }
    Ok(processes)
}

/// Each side's lines by round, base first.
#[must_use]
pub fn by_side(processes: &[Process]) -> [Vec<Vec<Line>>; 2] {
    let of = |side: &str| -> Vec<Vec<Line>> {
        let mut found: Vec<&Process> = processes.iter().filter(|p| p.side == side).collect();
        found.sort_by_key(|p| p.round);
        found.into_iter().map(|p| p.lines.clone()).collect()
    };
    [of("base"), of("tree")]
}

fn run_side(
    name: &str,
    exe: &Path,
    round: usize,
    at: Option<Reservation>,
) -> Result<(Vec<Line>, Watched), String> {
    let shown = exe.display().to_string();
    let watched = match at {
        Some(at) => pinned(exe, at)?,
        None => run_step(name, &shown, round),
    };
    finish(name, &shown, round, watched)
}

/// `exe` pinned to `at.cpu` and watched; a failure names the command
/// that reproduces it.
fn pinned(exe: &Path, at: Reservation) -> Result<Watched, String> {
    let args = [ORDERS.to_string(), RUNS.to_string()];
    run_pinned(exe, &args, at, RUN_DEADLINE).map_err(|why| {
        format!(
            "{why}; reproduce: taskset -c {} {} {ORDERS} {RUNS}",
            at.cpu,
            exe.display()
        )
    })
}

/// A finished process's lines, refused when it failed or printed other
/// orders or runs.
fn finish(
    name: &str,
    shown: &str,
    round: usize,
    watched: Watched,
) -> Result<(Vec<Line>, Watched), String> {
    if !watched.passed {
        return Err(format!(
            "the {name}'s vapors-microbench failed in round {round}; reproduce: {shown} {ORDERS} \
             {RUNS}\n{}",
            watched.output
        ));
    }
    println!(
        "microbench: {name} round {round} in {:.1} s",
        watched.wall.as_secs_f64()
    );
    let reproduce = |why: String| format!("{why}; reproduce: {shown} {ORDERS} {RUNS}");
    let lines =
        as_asked(lines(&watched.output).map_err(reproduce)?, ORDERS, RUNS).map_err(reproduce)?;
    for diagnostic in side_diagnostics(name, &watched.output).map_err(reproduce)? {
        println!("microbench: {name} round {round}: {diagnostic}");
    }
    Ok((lines, watched))
}

/// The diagnostic lines of the `name` side's `output`. The tree's binary
/// must print the search's once; the base may predate the diagnostic.
fn side_diagnostics<'a>(name: &str, output: &'a str) -> Result<Vec<&'a str>, String> {
    let found = diagnostics(output)?;
    if name == "tree" {
        one_search(&found)?;
    }
    Ok(found)
}

/// A plain run, as a step; only its output, result and wall time are
/// filled in.
fn run_step(name: &str, shown: &str, round: usize) -> Watched {
    let (orders, runs) = (ORDERS.to_string(), RUNS.to_string());
    let mut step = Step::new(
        &format!("{name} round {round}"),
        shown,
        &[&orders, &runs],
        "see above",
    );
    step.deadline = Some(RUN_DEADLINE);
    let outcome = command::run(&step);
    Watched {
        output: outcome.output,
        passed: outcome.passed,
        wall: outcome.duration,
        ..Watched::default()
    }
}

#[cfg(test)]
#[path = "microbench_rounds_tests.rs"]
mod tests;
