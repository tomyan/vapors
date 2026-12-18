//! `--scaling <change>`: the change at each size of [`SIZES`], counted
//! in instructions, tabled and judged; for `Idle`, then the page left
//! alone at each size (`idle_run.rs`, property 6), after the
//! instruction verdict passes: one failure is reported at a time.

use vapors_gpu_harness::Gpu;

use crate::instruction_samples::InstructionSamples;
use crate::instructions_check::{checked_counter, samples_counted};
use crate::rows::{RowChange, Rows};
use crate::run::{Samples, Settings};
use crate::sampler::Sampler;
use crate::scaling::{AtSize, SIZES};
use crate::scaling_kinds::{by_kind, enough_frames, per_kind};
use crate::scaling_report::{scaling_section, verdicts};
use crate::spans::PhaseClock;
use crate::stats::median_count;
use crate::workloads::settings_for;

/// Runs `change` at every size, prints a table per kind of frame and
/// the verdicts.
///
/// # Errors
/// Counts that cannot be trusted (no counter, a multiplexed reading, a
/// phase timed and not counted), a size missing a phase, or growth
/// beyond the tolerance in any kind of frame.
pub fn run(gpu: &Gpu, change: RowChange, settings: Settings) -> Result<(), String> {
    let mut timer = Sampler::with_clock(gpu, PhaseClock::with_instructions(checked_counter()?));
    let measured = SIZES
        .iter()
        .map(|&rows| measure(&mut timer, rows, change, settings))
        .collect::<Result<Vec<_>, _>>()?;
    let kinds = per_kind(change, measured)?;
    for (title, scaling) in &kinds {
        println!("{}", scaling_section(title, scaling));
    }
    println!("{}", verdicts(change, &kinds)?);
    if matches!(change, RowChange::Idle) {
        crate::idle_run::run(&mut timer, settings)?;
    }
    Ok(())
}

/// One size's medians, one per kind of frame `change` makes.
fn measure(
    timer: &mut Sampler,
    rows: usize,
    change: RowChange,
    settings: Settings,
) -> Result<Vec<AtSize>, String> {
    let name = format!("{rows} rows, {change:?}");
    let reproduce = format!(
        "vapors-perf {} {} --scaling {change:?}",
        settings.runs, settings.warmup
    );
    let workload = &mut Rows::new(rows, change);
    let settings = settings_for(Some(rows), settings);
    enough_frames(change, settings.runs)?;
    let samples = timer
        .sample(workload, settings)
        .map_err(|e| format!("{name}: {e}; reproduce: {reproduce}"))?;
    samples_counted(&name, &samples)?;
    println!("{}", workload.splices().line(rows));
    let drains = drain_lines(rows, &samples, change.frame_kinds())
        .map_err(|e| format!("{name}: {e}; reproduce: {reproduce}"))?;
    for line in drains {
        println!("{line}");
    }
    by_kind(rows, &samples, change.frame_kinds())
}

/// Each kind's drains after its frames, one line per kind: reported,
/// not judged (DEC-B-PERF).
pub(crate) fn drain_lines(
    rows: usize,
    samples: &Samples,
    kinds: &[&str],
) -> Result<Vec<String>, String> {
    let line = |(kind, name): (usize, &&str)| {
        let of_kind = samples.of_kind(kind, kinds.len())?;
        let drains = crate::drain::drain_line(&of_kind.drained);
        Ok(format!("{rows} rows, {name}: {drains}"))
    };
    kinds.iter().enumerate().map(line).collect()
}

/// The median count of the frame and of each phase `samples` recorded.
///
/// # Errors
/// A recorded phase that is not in [`PHASES`]: the judge does not know it.
#[cfg(test)] // the tests' reading of one size; `scaling_kinds` reads any kind
pub(crate) fn at_size(rows: usize, samples: &Samples, known: &[&str]) -> Result<AtSize, String> {
    medians(rows, kept_counts(rows, samples)?, known)
}

pub(crate) fn kept_counts(rows: usize, samples: &Samples) -> Result<&InstructionSamples, String> {
    samples
        .instructions
        .as_ref()
        .ok_or_else(|| format!("{rows} rows: no instruction counts were taken"))
}

pub(crate) fn medians(
    rows: usize,
    kept: &InstructionSamples,
    known: &[&str],
) -> Result<AtSize, String> {
    if let Some(unknown) = kept.phases.keys().find(|p| !known.contains(&p.as_str())) {
        return Err(unknown_phase(rows, unknown));
    }
    let named = std::iter::once(("frame (CPU)", &kept.frame))
        .chain(kept.phases.iter().map(|(p, counts)| (p.as_str(), counts)));
    let phases = named
        .map(|(phase, counts)| Ok((phase.to_owned(), median(rows, phase, counts)?)))
        .collect::<Result<_, String>>()?;
    Ok(AtSize { rows, phases })
}

fn median(rows: usize, phase: &str, counts: &[u64]) -> Result<u64, String> {
    median_count(counts).ok_or_else(|| format!("{rows} rows: no samples of phase {phase}"))
}

fn unknown_phase(rows: usize, phase: &str) -> String {
    format!(
        "{rows} rows: phase {phase} was recorded and is not in report::PHASES, so \
         --scaling cannot judge it; add it to PHASES in crates/perf/src/report.rs"
    )
}

#[cfg(test)]
#[path = "scaling_run_tests.rs"]
mod tests;
