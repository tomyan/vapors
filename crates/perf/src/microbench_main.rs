//! `vapors-microbench <orders> <runs>`: each microbench scenario
//! (`vapors_gui_bench_app::microbench`, `docs/perf/microbench.md` layer
//! 2) on a dashboard of `<orders>` orders, [`WARMUP`] runs unkept then
//! `<runs>` kept, each update's instructions counted and wall time taken;
//! one line per scenario (`microbench_line.rs`), which `cargo xtask
//! microbench` reads; then the search for the renamed scenario's row,
//! counted the same way on a diagnostic line it prints and does not judge
//! (`microbench_search.rs`). Built with the judged profile only.

use vapors_gui_bench_app::microbench::Scenario;
use vapors_perf::build_profile::BUILT;
use vapors_perf::instructions_check::checked_counter;
use vapors_perf::microbench_args::{arguments, judged_build};
use vapors_perf::microbench_line::line;
use vapors_perf::microbench_run::measure;
use vapors_perf::microbench_search::{measure_search, search_line};

/// Unkept runs before the kept ones; the first is also the run every
/// other run's work is compared with (`microbench_run::measure`).
const WARMUP: usize = 2;

fn main() {
    if let Err(error) = run() {
        eprintln!("FAIL microbench: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    judged_build(BUILT)?;
    let (orders, runs) = arguments(std::env::args().skip(1))?;
    let mut counter = checked_counter()?;
    for scenario in Scenario::ALL {
        let measured = measure(&mut counter, (scenario, orders), (WARMUP, runs))?;
        println!("{}", line(&measured)?);
    }
    let searched = measure_search(&mut counter, orders, (WARMUP, runs))?;
    println!("{}", search_line(&searched)?);
    Ok(())
}
