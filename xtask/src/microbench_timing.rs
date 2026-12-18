//! The advisory wall-time verdict of `cargo xtask microbench --timing`
//! (`docs/perf/microbench.md`, "Timings on a reserved core"). Per
//! scenario: the median over rounds of each round's wall median, each
//! side's spread, and `slower`, `faster`, `same` or `withheld`. A run's
//! verdicts are all withheld when its processes left the reserved CPU,
//! when other work took more than [`MAX_INTERFERENCE_BP`] of the reserved
//! CPU or its sibling, or when the reserved CPU's clock drifted more than
//! [`MAX_CLOCK_DRIFT_BP`] between processes. Never sets the exit code.

use super::cpu::Reservation;
use super::line::Line;
use super::verdict::{median, spread_bp};
use super::watch::Watched;

// The three limits below are kept strict on purpose (coordinator, DEC-S4,
// 2026-12-18): Tom asked for unreliable verdicts to be withheld. On this
// machine every timing verdict of the first five runs was withheld, chiefly
// for the sibling (docs/perf/microbench.md, "What the first timing runs
// showed").

/// The smallest change of wall time reported as slower or faster, in
/// hundredths of a percent; a side spreading half of it or more withholds
/// the verdict. A/A round medians spread 3 to 10% in the first runs, so
/// most verdicts are withheld for this alone.
pub const MIN_EFFECT_BP: u64 = 200;
/// The largest share of a process's run that other work may take on the
/// reserved CPU or its sibling. The first runs measured 7 to 28% on the
/// sibling, from a process the run may not move.
pub const MAX_INTERFERENCE_BP: u64 = 500;
/// The largest range of the processes' median clocks over their median.
/// The first quiet runs ranged 3500 to 3693 MHz (5%).
pub const MAX_CLOCK_DRIFT_BP: u64 = 200;

/// Clock ticks per second in `/proc` (`getconf CLK_TCK` here).
pub(super) const TICKS_PER_SECOND: u64 = 100;

/// One measured process: its side, round, lines and watch.
pub struct Process {
    /// `base` or `tree`.
    pub side: &'static str,
    /// Its round.
    pub round: usize,
    /// Its scenario lines.
    pub lines: Vec<Line>,
    /// What ran where while it ran.
    pub watched: Watched,
}

/// A scenario's wall-time verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Timing {
    /// The tree is slower by this many hundredths of a percent.
    Slower(u64),
    /// The tree is faster by this many.
    Faster(u64),
    /// Within [`MIN_EFFECT_BP`] either way.
    Same,
    /// Not judged, and why.
    Withheld(String),
}

/// Other work's share of a process's run on the reserved CPU and on its
/// sibling, in hundredths of a percent.
#[must_use]
pub fn interference_bp(watched: &Watched) -> [u64; 2] {
    let millis = u64::try_from(watched.wall.as_millis()).unwrap_or(u64::MAX);
    let run = (millis.saturating_mul(TICKS_PER_SECOND) / 1000).max(1);
    let other = watched.reserved_busy.saturating_sub(watched.own_ticks);
    [other * 10_000 / run, watched.sibling_busy * 10_000 / run]
}

/// Why every verdict of these processes is withheld; empty when none.
#[must_use]
pub fn run_doubts(processes: &[Process], at: Reservation) -> Vec<String> {
    let mut doubts = Vec::new();
    for process in processes {
        doubts.extend(process_doubts(process, at));
    }
    let clocks: Vec<u64> = processes
        .iter()
        .filter_map(|p| median_mhz(&p.watched))
        .collect();
    if clocks.len() == processes.len() && spread_bp(&clocks) > MAX_CLOCK_DRIFT_BP {
        doubts.push(format!(
            "the reserved CPU's median clock ranged {}..{} MHz between processes, over {MAX_CLOCK_DRIFT_BP} bp",
            clocks.iter().min().unwrap_or(&0),
            clocks.iter().max().unwrap_or(&0)
        ));
    }
    doubts
}

fn process_doubts(process: &Process, at: Reservation) -> Vec<String> {
    let name = format!("{} round {}", process.side, process.round);
    let watched = &process.watched;
    let mut doubts = Vec::new();
    if watched.cpus_seen.iter().ne([at.cpu].iter()) {
        doubts.push(format!(
            "{name} was seen on CPUs {:?}, not only {}",
            watched.cpus_seen, at.cpu
        ));
    }
    let [reserved, sibling] = interference_bp(watched);
    if reserved.max(sibling) > MAX_INTERFERENCE_BP {
        doubts.push(format!(
            "{name}: other work took {reserved} bp of the reserved CPU and {sibling} bp of its sibling, over {MAX_INTERFERENCE_BP} bp"
        ));
    }
    if median_mhz(watched).is_none() {
        doubts.push(format!("{name}: the reserved CPU's clock was not read"));
    }
    doubts
}

/// The median of a process's clock samples, MHz.
#[must_use]
pub fn median_mhz(watched: &Watched) -> Option<u64> {
    (!watched.mhz.is_empty()).then(|| median(&watched.mhz))
}

/// `scenario`'s wall-time median and spread on one side: the median over
/// rounds of each round's wall median, µs, and the spread in bp.
///
/// # Errors
/// A round without the scenario.
pub fn wall(side: &[&Process], scenario: &str) -> Result<(u64, u64), String> {
    let walls = side
        .iter()
        .map(|process| {
            process
                .lines
                .iter()
                .find(|line| line.scenario == scenario)
                .map(|line| line.wall_us[0])
                .ok_or_else(|| {
                    format!(
                        "{} round {} printed no {scenario} line; fix: read that round's output above",
                        process.side, process.round
                    )
                })
        })
        .collect::<Result<Vec<u64>, String>>()?;
    Ok((median(&walls), spread_bp(&walls)))
}

/// The verdict on `tree` against `base`, each (median µs, spread bp),
/// given the run's doubts.
#[must_use]
pub fn timing(base: (u64, u64), tree: (u64, u64), doubts: &[String]) -> Timing {
    if let Some(first) = doubts.first() {
        return Timing::Withheld(first.clone());
    }
    let widest = base.1.max(tree.1);
    if widest * 2 >= MIN_EFFECT_BP {
        return Timing::Withheld(format!(
            "a side's round medians spread {widest} bp, half or more of the {MIN_EFFECT_BP} bp to detect"
        ));
    }
    if base.0 == 0 {
        return Timing::Withheld("the base's wall median is 0 µs, too short to time".to_owned());
    }
    let change = base.0.abs_diff(tree.0) * 10_000 / base.0;
    if change <= MIN_EFFECT_BP {
        Timing::Same
    } else if tree.0 > base.0 {
        Timing::Slower(change)
    } else {
        Timing::Faster(change)
    }
}

#[cfg(test)]
#[path = "microbench_timing_tests.rs"]
mod tests;
