//! `cargo xtask microbench [--base <rev>]`: the microbench's layer 2
//! (`docs/perf/microbench.md`). Builds `vapors-microbench` with the
//! judged profile at the base (the merge-base with origin/main unless
//! `--base` names one), in a worktree of its own, and at this clean tree;
//! runs the two in alternating rounds; prints a row per scenario; ends
//! `microbench: pass|fail|withheld <base>..<tree>` and exits 1 unless it
//! passed. Instructions are judged (`microbench_verdict.rs`); wall time
//! is printed only. Not in ci or the gate: GitHub's runners have no PMU.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use crate::microbench_line::{Line, as_asked, lines};
use crate::microbench_table::{HEADER, Row, row};
use crate::microbench_verdict::{Verdict, scenarios, summary, verdict, work_moved};
use crate::report::Reporter;
use crate::steps::Step;
use crate::{command, fail, microbench_build};

/// The orders the scenarios run on: the benchmark's 3000, as
/// gui-bench-app's tests name it (`tests/gpu_filter_band_pixels.rs`).
const ORDERS: u64 = 3000;
/// Kept runs per scenario in each process.
const RUNS: u64 = 15;
/// Processes per side, base and tree alternating, the first of each
/// round swapped every round so neither side always runs first.
const ROUNDS: usize = 4;

/// One process's five scenarios: the slowest of 48 measured took 40.8 s,
/// under load (2026-12-18, docs/perf/microbench.md, "Layer 2 cost").
const RUN_DEADLINE: Duration = Duration::from_mins(3);

/// Runs the comparison, ending with the verdict line.
pub fn run(base: Option<&str>, reporter: &Reporter) -> ExitCode {
    match compare(base, reporter) {
        Ok(code) => code,
        Err(why) => fail("microbench", &why),
    }
}

fn compare(base: Option<&str>, reporter: &Reporter) -> Result<ExitCode, String> {
    let (base, tree) = microbench_build::revisions(base)?;
    println!("microbench: base {base}, tree {tree}");
    let exes = microbench_build::built(&base, reporter)?;
    let rounds = rounds(&exes)?;
    let reproduce = |why: String| format!("{why}; reproduce: cargo xtask microbench --base {base}");
    let rows = rows(&rounds).map_err(reproduce)?;
    Ok(report(&rows, &base, &tree))
}

/// [`ROUNDS`] runs of each side, alternating: each side's lines by round.
fn rounds(exes: &[(&str, PathBuf); 2]) -> Result<[Vec<Vec<Line>>; 2], String> {
    let mut by_side: [Vec<Vec<Line>>; 2] = [Vec::new(), Vec::new()];
    for round in 0..ROUNDS {
        let order = if round % 2 == 0 { [0, 1] } else { [1, 0] };
        for side in order {
            let (name, exe) = &exes[side];
            by_side[side].push(run_side(name, exe, round)?);
        }
    }
    Ok(by_side)
}

fn run_side(name: &str, exe: &Path, round: usize) -> Result<Vec<Line>, String> {
    let shown = exe.display().to_string();
    let (orders, runs) = (ORDERS.to_string(), RUNS.to_string());
    let mut step = Step::new(
        &format!("{name} round {round}"),
        &shown,
        &[&orders, &runs],
        "see above",
    );
    step.deadline = Some(RUN_DEADLINE);
    let outcome = command::run(&step);
    if !outcome.passed {
        return Err(format!(
            "the {name}'s vapors-microbench failed in round {round}; reproduce: {shown} {ORDERS} \
             {RUNS}\n{}",
            outcome.output
        ));
    }
    println!(
        "microbench: {name} round {round} in {:.1} s",
        outcome.duration.as_secs_f64()
    );
    let reproduce = |why: String| format!("{why}; reproduce: {shown} {ORDERS} {RUNS}");
    as_asked(lines(&outcome.output).map_err(reproduce)?, ORDERS, RUNS).map_err(reproduce)
}

/// A row per scenario, in the order the base's first round printed them.
fn rows([base, tree]: &[Vec<Vec<Line>>; 2]) -> Result<Vec<Row>, String> {
    scenarios(base, tree)?
        .into_iter()
        .map(|scenario| compared(scenario, base, tree))
        .collect()
}

fn compared(scenario: String, base: &[Vec<Line>], tree: &[Vec<Line>]) -> Result<Row, String> {
    let base = summary("base", &scenario, base)?;
    let tree = summary("tree", &scenario, tree)?;
    let moved = work_moved(&base, &tree)?;
    let verdict = verdict(&base, &tree);
    Ok(Row {
        scenario,
        base,
        tree,
        verdict,
        moved,
    })
}

/// Prints the table, a line per scenario that rose or was withheld, and
/// the verdict line; the exit code.
fn report(rows: &[Row], base: &str, tree: &str) -> ExitCode {
    println!("{HEADER}");
    for each in rows {
        println!("{}", row(each));
    }
    for line in rows.iter().filter_map(|each| note(each, base)) {
        println!("{line}");
    }
    let word = verdict_word(rows);
    println!("microbench: {word} {}..{}", short(base), short(tree));
    if word == "pass" {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// What a scenario that rose or was withheld says, naming the metric,
/// both values and the command that reproduces it.
fn note(each: &Row, base: &str) -> Option<String> {
    let reproduce = format!("reproduce: cargo xtask microbench --base {}", short(base));
    match &each.verdict {
        Verdict::Held => None,
        Verdict::Rose(bp) => Some(format!(
            "microbench: {} instructions rose {}.{:02}% (base {}, tree {}), over the {} bp \
             allowed; fix: find what the change makes this update do (its work counts above, \
             cargo nextest run -p vapors-gui-bench-app work); {reproduce}",
            each.scenario,
            bp / 100,
            bp % 100,
            each.base.instructions,
            each.tree.instructions,
            crate::microbench_verdict::MAX_RISE_BP
        )),
        Verdict::Withheld(why) => Some(format!(
            "microbench: {} not judged: {why}; rerun when the machine is quieter; {reproduce}",
            each.scenario
        )),
    }
}

/// `fail` when any scenario rose, else `withheld` when any was not
/// judged, else `pass`.
fn verdict_word(rows: &[Row]) -> &'static str {
    let any = |want: fn(&Verdict) -> bool| rows.iter().any(|each| want(&each.verdict));
    if any(|v| matches!(v, Verdict::Rose(_))) {
        "fail"
    } else if any(|v| matches!(v, Verdict::Withheld(_))) {
        "withheld"
    } else {
        "pass"
    }
}

fn short(sha: &str) -> &str {
    &sha[..8.min(sha.len())]
}
