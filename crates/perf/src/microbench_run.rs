//! One microbench scenario run again and again (`docs/perf/microbench.md`,
//! layer 2): each run prepares a fresh dashboard, then counts the
//! instructions and times the wall clock around the scenario's update
//! alone (`vapors_gui_bench_app::microbench`). Every run must do the same
//! work: a scenario whose counts differ between runs is refused, since
//! its instructions would not compare.

use std::time::{Duration, Instant};

use vapors_gui_bench_app::microbench::{Scenario, Work};

use crate::instructions::InstructionCounter;

/// What a scenario's kept runs measured.
#[derive(Debug)]
pub struct Measured {
    /// The scenario.
    pub scenario: Scenario,
    /// The dashboard's order count.
    pub orders: usize,
    /// The work every run did.
    pub work: Work,
    /// Instructions of each kept run's update.
    pub instructions: Vec<u64>,
    /// Wall time of each kept run's update.
    pub wall: Vec<Duration>,
}

/// One run's update: its work, instructions and wall time.
struct Run {
    work: Work,
    instructions: u64,
    wall: Duration,
}

/// Runs `scenario` on `orders` orders `warmup` times unkept, then `runs`
/// times kept. The first warmup run is the one every other run's work is
/// compared with.
///
/// # Errors
/// `warmup` or `runs` is 0, a counter read fails, or a run's work differs
/// from the first run's, naming both.
pub fn measure(
    counter: &mut InstructionCounter,
    (scenario, orders): (Scenario, usize),
    (warmup, runs): (usize, usize),
) -> Result<Measured, String> {
    if warmup == 0 || runs == 0 {
        return Err(format!(
            "{warmup} warmup and {runs} kept runs; each needs at least 1 (the first \
             warmup run is what the others are compared with). Fix: vapors-microbench <orders> \
             <runs> with runs of 1 or more"
        ));
    }
    let first = run_once(counter, scenario, orders)?;
    let mut measured = Measured {
        scenario,
        orders,
        work: first.work,
        instructions: Vec::with_capacity(runs),
        wall: Vec::with_capacity(runs),
    };
    for at in 1..warmup + runs {
        let run = run_once(counter, scenario, orders)?;
        same_work(&measured, at, &run.work)?;
        if at >= warmup {
            measured.instructions.push(run.instructions);
            measured.wall.push(run.wall);
        }
    }
    Ok(measured)
}

fn run_once(
    counter: &mut InstructionCounter,
    scenario: Scenario,
    orders: usize,
) -> Result<Run, String> {
    let prepared = scenario.prepare(orders);
    let before = counter.read()?;
    let started = Instant::now();
    let done = prepared.act();
    let wall = started.elapsed();
    let after = counter.read()?;
    Ok(Run {
        work: done.work(),
        instructions: after - before,
        wall,
    })
}

/// Refuses a run whose work differs from the scenario's first.
fn same_work(measured: &Measured, at: usize, work: &Work) -> Result<(), String> {
    if *work == measured.work {
        return Ok(());
    }
    Err(format!(
        "{} on {} orders did other work in run {at} than in run 0, so its \
         instructions do not compare; run 0 {:?}, run {at} {work:?}. Fix: find what in the \
         update depends on more than the page (cargo nextest run -p vapors-gui-bench-app \
         work pins each scenario's counts)",
        measured.scenario.name(),
        measured.orders,
        measured.work
    ))
}

#[cfg(test)]
#[path = "microbench_run_tests.rs"]
mod tests;
