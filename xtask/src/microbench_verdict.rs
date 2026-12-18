//! Judging a tree's microbench rounds against its base's
//! (`docs/perf/microbench.md`, layer 2): per scenario, the median over
//! rounds of each round's instruction median, the spread of those round
//! medians, and the work counts. Only instructions are judged; wall time
//! is reported and never judged.

use super::line::Line;

/// The largest rise of a scenario's instructions over the base's that
/// passes, in hundredths of a percent: about twice the largest difference
/// five A/A runs showed, 13 bp (2026-12-18, docs/perf/microbench.md,
/// "Layer 2 noise").
pub const MAX_RISE_BP: u64 = 30;

/// The largest spread of one side's round medians that is judged, in
/// hundredths of a percent: wider, and the verdict is withheld, which
/// wins over a rise. About twice the largest spread measured: 21 bp in
/// the A/A runs, 24 bp on the regressed side of the A/B after them.
pub const MAX_SPREAD_BP: u64 = 50;

/// One side's rounds of one scenario, summarised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Median over rounds of each round's instruction median.
    pub instructions: u64,
    /// (max − min) of the round medians over their median, in hundredths
    /// of a percent.
    pub spread_bp: u64,
    /// Median over rounds of each round's wall median, microseconds.
    pub wall_us: u64,
    /// The work counts, the same in every round.
    pub work: Vec<(String, u64)>,
}

/// What a scenario's comparison says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The tree's instructions are within [`MAX_RISE_BP`] of the base's, or
    /// below them.
    Held,
    /// The tree's instructions rose by more than [`MAX_RISE_BP`], by this
    /// many hundredths of a percent.
    Rose(u64),
    /// Not judged: a side's spread is over [`MAX_SPREAD_BP`].
    Withheld(String),
}

/// The summary of `scenario` over `rounds`, each round one run's lines.
///
/// # Errors
/// A round without the scenario, or one whose work counts differ from the
/// first round's, naming the side, scenario and round.
pub fn summary(side: &str, scenario: &str, rounds: &[Vec<Line>]) -> Result<Summary, String> {
    let found = rounds
        .iter()
        .enumerate()
        .map(|(round, lines)| of_round(side, scenario, round, lines))
        .collect::<Result<Vec<&Line>, String>>()?;
    let first = consistent(side, scenario, &found)?;
    let medians: Vec<u64> = found.iter().map(|line| line.instructions[0]).collect();
    let walls: Vec<u64> = found.iter().map(|line| line.wall_us[0]).collect();
    Ok(Summary {
        instructions: median(&medians),
        spread_bp: spread_bp(&medians),
        wall_us: median(&walls),
        work: first.work.clone(),
    })
}

/// The first round's line, when every round did its work and counted
/// instructions.
fn consistent<'a>(side: &str, scenario: &str, found: &[&'a Line]) -> Result<&'a Line, String> {
    let first = found.first().ok_or_else(|| {
        format!("{side} has no rounds; fix: run `cargo xtask microbench` again and read its output")
    })?;
    if let Some(round) = found.iter().position(|line| line.work != first.work) {
        return Err(format!(
            "{side} {scenario} did other work in round {round} than in round 0, so its \
             instructions do not compare; fix: cargo nextest run -p vapors-gui-bench-app work"
        ));
    }
    if found.iter().any(|line| line.instructions[0] == 0) {
        return Err(format!(
            "{side} {scenario} counted 0 instructions in a round, so the counter did not count \
             and nothing can be judged; fix: check perf events here \
             (cargo nextest run -p vapors-perf instructions)"
        ));
    }
    Ok(first)
}

fn of_round<'a>(
    side: &str,
    scenario: &str,
    round: usize,
    lines: &'a [Line],
) -> Result<&'a Line, String> {
    lines
        .iter()
        .find(|line| line.scenario == scenario)
        .ok_or_else(|| format!("{side} round {round} printed no {scenario} line; fix: read that round's output above"))
}

/// The scenarios the base's first round printed, in order, when every
/// round of both sides printed the same.
///
/// # Errors
/// No rounds or no scenarios, or a round that printed other scenarios,
/// naming the side and round.
pub fn scenarios(base: &[Vec<Line>], tree: &[Vec<Line>]) -> Result<Vec<String>, String> {
    let first = names(base.first().map_or(&[][..], Vec::as_slice));
    if first.is_empty() {
        return Err(
            "the base's first round printed no scenarios, so nothing can be \
                    judged; fix: run its vapors-microbench by hand and read its output"
                .to_owned(),
        );
    }
    for (side, rounds) in [("base", base), ("tree", tree)] {
        if let Some(round) = rounds.iter().position(|lines| names(lines) != first) {
            return Err(format!(
                "{side} round {round} printed the scenarios {:?}, not {first:?} as \
                 base round 0 did, so they do not compare; fix: run both sides' \
                 vapors-microbench by hand, and give a --base that runs the same scenarios",
                names(&rounds[round])
            ));
        }
    }
    Ok(first)
}

fn names(lines: &[Line]) -> Vec<String> {
    lines.iter().map(|line| line.scenario.clone()).collect()
}

/// The verdict on `tree` against `base`.
#[must_use]
pub fn verdict(base: &Summary, tree: &Summary) -> Verdict {
    let widest = base.spread_bp.max(tree.spread_bp);
    if widest > MAX_SPREAD_BP {
        return Verdict::Withheld(format!(
            "a side's round medians spread {widest} bp, over {MAX_SPREAD_BP} bp"
        ));
    }
    match rise_bp(base.instructions, tree.instructions) {
        Some(rise) if rise > MAX_RISE_BP => Verdict::Rose(rise),
        _ => Verdict::Held,
    }
}

/// How far `tree` is above `base`, in hundredths of a percent; `None`
/// when it is not above.
#[must_use]
pub fn rise_bp(base: u64, tree: u64) -> Option<u64> {
    (tree > base && base > 0).then(|| (tree - base) * 10_000 / base)
}

/// The work counts that differ between `base` and `tree`: (name, base, tree).
///
/// # Errors
/// The two print other counts (a count added or renamed between them),
/// naming both lists.
pub fn work_moved(base: &Summary, tree: &Summary) -> Result<Vec<(String, u64, u64)>, String> {
    let names = |summary: &Summary| -> Vec<String> {
        summary.work.iter().map(|(name, _)| name.clone()).collect()
    };
    if names(base) != names(tree) {
        return Err(format!(
            "the base prints the work counts {:?} and the tree {:?}, so they do not \
             compare; fix: give a --base whose vapors-microbench prints the same counts",
            names(base),
            names(tree)
        ));
    }
    let moved = base.work.iter().zip(&tree.work).filter(|(b, t)| b != t);
    Ok(moved
        .map(|((name, b), (_, t))| (name.clone(), *b, *t))
        .collect())
}

/// The nearest-rank median of `values`, which are not empty.
pub(crate) fn median(values: &[u64]) -> u64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    sorted[(sorted.len() - 1) / 2]
}

pub(crate) fn spread_bp(values: &[u64]) -> u64 {
    let (low, high) = (values.iter().min(), values.iter().max());
    match (low, high, median(values)) {
        (Some(low), Some(high), mid) if mid > 0 => (high - low) * 10_000 / mid,
        _ => 0,
    }
}

#[cfg(test)]
#[path = "microbench_verdict_tests.rs"]
mod tests;
