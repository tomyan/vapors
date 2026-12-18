//! The `--timing` parts of `cargo xtask microbench` that touch the
//! machine or print (`docs/perf/microbench.md`, "Timings on a reserved
//! core"): reserving a core, holding xtask's quiet lock for the run, and
//! the advisory report. The judgements are `microbench_timing.rs`.

use std::time::Duration;

use super::cpu::{Reservation, choose, cores, cpu_list, ticks};
use super::rounds::{ROUNDS, RUN_DEADLINE};
use super::timing::{
    Process, TICKS_PER_SECOND, Timing, interference_bp, median_mhz, run_doubts, timing, wall,
};
use crate::quiet_lock::{Form, Holder, Quiet, WAIT, take};

/// How long the CPUs' busy time is read before choosing a core.
const PREFLIGHT: Duration = Duration::from_secs(5);
/// The quiet hold: every process at its deadline, the preflight and a
/// minute; it ends when this process does, so it is normally much shorter.
const HOLD: Duration =
    Duration::from_secs(2 * ROUNDS as u64 * RUN_DEADLINE.as_secs() + PREFLIGHT.as_secs() + 60);

/// The least busy physical core without CPU 0 over [`PREFLIGHT`].
///
/// # Errors
/// The topology or `/proc/stat` does not read, or there is no such core.
pub fn reserve() -> Result<Reservation, String> {
    let read = |path: &str| {
        std::fs::read_to_string(path).map_err(|e| {
            format!("{path}: {e}; fix: timings need Linux's sysfs and /proc; run on the host, not a container")
        })
    };
    let online = cpu_list(&read("/sys/devices/system/cpu/online")?)?;
    let lists = online
        .iter()
        .map(|cpu| {
            read(&format!(
                "/sys/devices/system/cpu/cpu{cpu}/topology/core_cpus_list"
            ))
        })
        .collect::<Result<Vec<String>, String>>()?;
    let before = ticks(&read("/proc/stat")?)?;
    std::thread::sleep(PREFLIGHT);
    let after = ticks(&read("/proc/stat")?)?;
    let allowed = allowed_cpus(&read("/proc/self/status")?)?;
    choose(&cores(&lists)?, &allowed, (&before, &after))
}

/// The CPUs `/proc/self/status`'s `text` allows this process.
///
/// # Errors
/// No `Cpus_allowed_list` line, or one that does not read.
pub fn allowed_cpus(text: &str) -> Result<Vec<usize>, String> {
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .ok_or("/proc/self/status has no Cpus_allowed_list line; fix: run on Linux")?;
    cpu_list(line.trim())
}

/// xtask's quiet lock for the run, so our own ci, test and gate runs wait.
///
/// # Errors
/// As [`take`].
pub fn hold() -> Result<Quiet, String> {
    let worktree = crate::quiet_wait::worktree();
    let holder = Holder::me(&worktree, HOLD, Form::Run, "microbench --timing");
    take(&crate::gate_lock::dir()?, holder, WAIT)
}

/// Prints each process's placement and what ran beside it, then a wall
/// time row per scenario, all advisory.
///
/// # Errors
/// A process without a scenario line.
pub fn print(processes: &[Process], at: Reservation, scenarios: &[String]) -> Result<(), String> {
    println!("timing: reserved CPU {} (sibling {:?})", at.cpu, at.sibling);
    for process in processes {
        println!("{}", record(process));
    }
    let doubts = run_doubts(processes, at);
    for doubt in &doubts {
        println!("timing: doubt: {doubt}");
    }
    println!("scenario   base wall us   tree wall us   spread b/t bp   timing (advisory)");
    let side =
        |name: &str| -> Vec<&Process> { processes.iter().filter(|p| p.side == name).collect() };
    for scenario in scenarios {
        let (base, tree) = (
            wall(&side("base"), scenario)?,
            wall(&side("tree"), scenario)?,
        );
        println!(
            "{scenario:<10} {:>12}   {:>12}   {:>6}/{:<6}   {}",
            base.0,
            tree.0,
            base.1,
            tree.1,
            shown(&timing(base, tree, &doubts))
        );
    }
    Ok(())
}

/// One process's line: CPUs seen, own time, others' share, clock, heat.
fn record(process: &Process) -> String {
    let watched = &process.watched;
    let [reserved, sibling] = interference_bp(watched);
    let celsius = |reading: Option<u64>| reading.map_or_else(|| "?".to_owned(), |c| c.to_string());
    format!(
        "timing: {} round {} on CPUs {:?}; own {}.{:02} s of {:.1} s; others {reserved} bp of the CPU, \
         {sibling} bp of the sibling; clock {}; {}..{} °C",
        process.side,
        process.round,
        watched.cpus_seen,
        watched.own_ticks / TICKS_PER_SECOND,
        watched.own_ticks % TICKS_PER_SECOND,
        watched.wall.as_secs_f64(),
        clock(watched),
        celsius(watched.celsius[0]),
        celsius(watched.celsius[1])
    )
}

/// The reserved CPU's clock over the run, or `not read`.
fn clock(watched: &super::watch::Watched) -> String {
    match (
        watched.mhz.iter().min(),
        watched.mhz.iter().max(),
        median_mhz(watched),
    ) {
        (Some(low), Some(high), Some(mid)) => format!("{low}..{high} MHz, median {mid}"),
        _ => "not read".to_owned(),
    }
}

fn shown(timing: &Timing) -> String {
    let percent = |bp: &u64| format!("{}.{:02}%", bp / 100, bp % 100);
    match timing {
        Timing::Slower(bp) => format!("slower {}", percent(bp)),
        Timing::Faster(bp) => format!("faster {}", percent(bp)),
        Timing::Same => "same".to_owned(),
        Timing::Withheld(why) => format!("withheld: {why}"),
    }
}

#[cfg(test)]
#[path = "microbench_timed_tests.rs"]
mod tests;
