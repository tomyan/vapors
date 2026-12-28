//! `cargo xtask microbench [--base <rev>]`: the microbench's layer 2
//! (`docs/perf/microbench.md`). Builds `vapors-microbench` with the
//! judged profile at the base (the merge-base with origin/main unless
//! `--base` names one), in a worktree of its own, and at this clean tree;
//! runs the two in alternating rounds; prints a row per scenario; ends
//! `microbench: pass|fail|withheld <base>..<tree>` and exits 1 unless it
//! passed. Instructions are judged (`microbench_verdict.rs`); wall time
//! is printed only. With `--timing`, every process is pinned to a
//! reserved core and watched, and an advisory wall-time verdict follows
//! (`microbench_timed.rs`). Not in ci or the gate: GitHub's runners have
//! no PMU.

#[path = "microbench_build.rs"]
mod build;
#[path = "microbench_cpu.rs"]
mod cpu;
#[path = "microbench_diagnostic.rs"]
mod diagnostic;
#[path = "microbench_line.rs"]
mod line;
#[path = "microbench_rounds.rs"]
mod rounds;
#[path = "microbench_table.rs"]
mod table;
#[path = "microbench_timed.rs"]
mod timed;
#[path = "microbench_timing.rs"]
mod timing;
#[path = "microbench_verdict.rs"]
mod verdict;
#[path = "microbench_watch.rs"]
mod watch;

use std::process::ExitCode;

use crate::fail;
use crate::report::Reporter;
use line::Line;
use rounds::{by_side, rounds};
use table::{HEADER, Row, row};
use verdict::{Verdict, scenarios, summary, verdict, work_moved};

/// Runs the comparison, ending with the verdict line; with `timing`,
/// pinned to a reserved core and followed by the advisory wall times.
pub fn run(base: Option<&str>, timing: bool, reporter: &Reporter) -> ExitCode {
    match compare(base, timing, reporter) {
        Ok(code) => code,
        Err(why) => fail("microbench", &why),
    }
}

fn compare(base: Option<&str>, timing: bool, reporter: &Reporter) -> Result<ExitCode, String> {
    let (base, tree) = build::revisions(base)?;
    println!("microbench: base {base}, tree {tree}");
    let exes = build::built(&base, reporter)?;
    let _quiet = timing.then(timed::hold).transpose()?;
    let at = timing.then(timed::reserve).transpose()?;
    let processes = rounds(&exes, at)?;
    let reproduce = |why: String| reproducing(&why, &base);
    let sides = by_side(&processes);
    let rows = rows(&sides).map_err(reproduce)?;
    if let Some(at) = at {
        let names: Vec<String> = rows.iter().map(|each| each.scenario.clone()).collect();
        timed::print(&processes, at, &names).map_err(reproduce)?;
    }
    Ok(report(&rows, &base, &tree))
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
            verdict::MAX_RISE_BP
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

/// `why`, then the command that reproduces the run on `base`.
fn reproducing(why: &str, base: &str) -> String {
    format!(
        "{why}; reproduce: cargo xtask microbench --base {}",
        short(base)
    )
}

fn short(sha: &str) -> &str {
    &sha[..8.min(sha.len())]
}

#[cfg(test)]
#[path = "microbench_tests.rs"]
mod tests;
