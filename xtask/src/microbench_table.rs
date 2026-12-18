//! The table `cargo xtask microbench` prints: a row per scenario with the
//! base's and tree's instructions, the change, each side's spread, the
//! wall times (advisory), the verdict and the work counts that moved.

use crate::microbench_verdict::{Summary, Verdict};

/// One scenario's comparison.
pub struct Row {
    /// The scenario's name.
    pub scenario: String,
    /// The base's summary.
    pub base: Summary,
    /// The tree's summary.
    pub tree: Summary,
    /// The verdict on the tree's instructions.
    pub verdict: Verdict,
    /// Work counts that differ: (name, base, tree).
    pub moved: Vec<(String, u64, u64)>,
}

/// The header line.
pub const HEADER: &str = "scenario   base instr   tree instr   change    spread b/t bp   wall us b/t (advisory)   verdict    work moved";

/// The row's line.
#[must_use]
pub fn row(row: &Row) -> String {
    format!(
        "{:<10} {:>11}  {:>11}  {:>8}  {:>6}/{:<6}   {:>9}/{:<9}          {:<10} {}",
        row.scenario,
        row.base.instructions,
        row.tree.instructions,
        change(row.base.instructions, row.tree.instructions),
        row.base.spread_bp,
        row.tree.spread_bp,
        row.base.wall_us,
        row.tree.wall_us,
        verdict(&row.verdict),
        moved(&row.moved)
    )
}

/// The tree's change from the base, in percent with two decimals.
#[must_use]
pub fn change(base: u64, tree: u64) -> String {
    if base == 0 {
        return "n/a".to_owned();
    }
    let (sign, delta) = if tree >= base {
        ('+', tree - base)
    } else {
        ('-', base - tree)
    };
    let bp = delta * 10_000 / base;
    format!("{sign}{}.{:02}%", bp / 100, bp % 100)
}

fn verdict(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Held => "held".to_owned(),
        Verdict::Rose(_) => "ROSE".to_owned(),
        Verdict::Withheld(_) => "withheld".to_owned(),
    }
}

fn moved(moved: &[(String, u64, u64)]) -> String {
    if moved.is_empty() {
        return "-".to_owned();
    }
    let each: Vec<String> = moved
        .iter()
        .map(|(name, b, t)| format!("{name} {b}->{t}"))
        .collect();
    each.join(", ")
}

#[cfg(test)]
#[path = "microbench_table_tests.rs"]
mod tests;
